//! Persistent whole-report cache keyed by content hashes.
//!
//! Cache entries are written atomically under a user cache directory, bounded
//! by entry count and total size, and validated before use (format version,
//! tool version, schema version, report mode and key echo). A cache hit skips
//! all parsing and rule evaluation, but discovery and content hashing still
//! run so a changed file always produces a new key. Cache I/O is best-effort:
//! failures never fail a scan.

use crate::config::Settings;
use crate::model::{Mode, Report};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CACHE_FORMAT_VERSION: u32 = 3;
const CACHE_FILE_LIMIT: u64 = 64 * 1024 * 1024;
const CACHE_EXT: &str = "json";

#[derive(Debug, Clone)]
pub struct CachePolicy {
    pub enabled: bool,
    pub dir: Option<PathBuf>,
    pub max_bytes: u64,
    pub max_entries: usize,
}

impl Default for CachePolicy {
    fn default() -> Self {
        CachePolicy {
            enabled: true,
            dir: None,
            max_bytes: 128 * 1024 * 1024,
            max_entries: 256,
        }
    }
}

impl CachePolicy {
    pub fn from_env() -> Self {
        let mut p = CachePolicy::default();
        if let Ok(v) = std::env::var("VIBELINT_NO_CACHE") {
            if matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            ) {
                p.enabled = false;
            }
        }
        if let Ok(v) = std::env::var("VIBELINT_CACHE") {
            if matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "off" | "no"
            ) {
                p.enabled = false;
            }
        }
        if let Some(dir) = std::env::var_os("VIBELINT_CACHE_DIR") {
            if !dir.is_empty() {
                p.dir = Some(PathBuf::from(dir));
            }
        }
        if let Ok(v) = std::env::var("VIBELINT_CACHE_MAX_MB") {
            if let Ok(mb) = v.trim().parse::<u64>() {
                p.max_bytes = mb.clamp(1, 4096) * 1024 * 1024;
            }
        }
        if let Ok(v) = std::env::var("VIBELINT_CACHE_MAX_ENTRIES") {
            if let Ok(n) = v.trim().parse::<usize>() {
                p.max_entries = n.clamp(1, 10_000);
            }
        }
        p
    }

    pub fn with_override(mut self, no_cache: bool, dir: Option<&Path>) -> Self {
        if no_cache {
            self.enabled = false;
        }
        if let Some(d) = dir {
            self.dir = Some(d.to_path_buf());
        }
        self
    }

    pub fn resolved_dir(&self) -> PathBuf {
        if let Some(d) = &self.dir {
            return d.clone();
        }
        if let Some(v) = std::env::var_os("VIBELINT_CACHE_DIR") {
            if !v.is_empty() {
                return PathBuf::from(v);
            }
        }
        default_cache_dir()
    }
}

/// OS-appropriate per-user cache directory.
pub fn default_cache_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(base) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(base).join("VibeLint").join("cache");
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(base) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(base).join("vibelint");
        }
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(home).join(".cache").join("vibelint");
        }
    }
    std::env::temp_dir().join("vibelint-cache")
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheEnvelope {
    format_version: u32,
    tool_version: String,
    key: String,
    created_unix: u64,
    report: Report,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cache_file(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("scan-{key}.{CACHE_EXT}"))
}

/// Stable settings fingerprint shared with the cache key.
pub fn settings_fingerprint(settings: &Settings) -> String {
    let mut h = blake3::Hasher::new();
    h.update(&settings.min_clone_tokens.to_le_bytes());
    h.update(&settings.max_complexity.to_le_bytes());
    h.update(&settings.max_file_bytes.to_le_bytes());
    h.update(b"\0g");
    h.update(settings.generated_mode.as_str().as_bytes());
    h.update(b"\0scope");
    h.update(settings.scan_mode.as_str().as_bytes());
    for list in [&settings.include, &settings.languages, &settings.ignore] {
        h.update(&(list.len() as u64).to_le_bytes());
        for item in list {
            h.update(&(item.len() as u64).to_le_bytes());
            h.update(item.as_bytes());
        }
    }
    h.update(b"\0e");
    h.update(&(settings.entries.len() as u64).to_le_bytes());
    for e in &settings.entries {
        h.update(&(e.len() as u64).to_le_bytes());
        h.update(e.as_bytes());
    }
    h.update(b"\0x");
    h.update(&(settings.exclude.len() as u64).to_le_bytes());
    for e in &settings.exclude {
        h.update(&(e.len() as u64).to_le_bytes());
        h.update(e.as_bytes());
    }
    h.finalize().to_hex().to_string()
}

/// Load and validate a cached scan report. Any mismatch or I/O error is a miss.
pub fn load(policy: &CachePolicy, key: &str) -> Option<Report> {
    if !policy.enabled {
        return None;
    }
    let path = cache_file(&policy.resolved_dir(), key);
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || meta.len() > CACHE_FILE_LIMIT {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    let env: CacheEnvelope = serde_json::from_slice(&bytes).ok()?;
    if env.format_version != CACHE_FORMAT_VERSION
        || env.tool_version != env!("CARGO_PKG_VERSION")
        || env.key != key
        || env.report.tool_version != env!("CARGO_PKG_VERSION")
        || env.report.mode != Mode::Scan
        || env.report.schema_version != crate::pipeline::SCHEMA_VERSION
        || env.report.roast.is_some()
    {
        return None;
    }
    Some(env.report)
}

/// Atomically store a scan report. Returns an error string for diagnostics but
/// callers treat cache failures as non-fatal.
pub fn store(policy: &CachePolicy, key: &str, report: &Report) -> Result<(), String> {
    if !policy.enabled {
        return Ok(());
    }
    if report.mode != Mode::Scan || report.roast.is_some() {
        return Ok(());
    }
    let dir = policy.resolved_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("cache directory: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    let envelope = CacheEnvelope {
        format_version: CACHE_FORMAT_VERSION,
        tool_version: env!("CARGO_PKG_VERSION").to_string(),
        key: key.to_string(),
        created_unix: now_unix(),
        report: report.clone(),
    };
    let bytes = serde_json::to_vec(&envelope).map_err(|e| format!("cache encode: {e}"))?;
    if bytes.len() as u64 > CACHE_FILE_LIMIT {
        return Ok(());
    }
    let mut tmp = tempfile::Builder::new()
        .prefix(".vibelint-cache-")
        .tempfile_in(&dir)
        .map_err(|e| format!("cache temp file: {e}"))?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.flush())
        .map_err(|e| format!("cache write: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = tmp
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o600));
    }
    tmp.persist(cache_file(&dir, key))
        .map_err(|e| format!("cache persist: {}", e.error))?;
    let _ = prune(policy, &dir);
    Ok(())
}

/// Remove expired/old cache entries so total bytes and entry count stay bounded.
pub fn prune(policy: &CachePolicy, dir: &Path) -> Result<usize, String> {
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e.to_string()),
    };
    let mut entries: Vec<(SystemTime, PathBuf, u64)> = Vec::new();
    for item in rd.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if !name.starts_with("scan-") || !name.ends_with(&format!(".{CACHE_EXT}")) {
            continue;
        }
        let Ok(meta) = item.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        entries.push((
            meta.modified().unwrap_or(UNIX_EPOCH),
            item.path(),
            meta.len(),
        ));
    }
    // Oldest first.
    entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut total: u64 = entries.iter().map(|e| e.2).sum();
    let mut count = entries.len();
    let mut removed = 0usize;
    let mut index = 0usize;
    while index < entries.len() && (total > policy.max_bytes || count > policy.max_entries) {
        // Keep at least the entry that was just written when the policy allows.
        if count <= 1 && total <= policy.max_bytes {
            break;
        }
        if fs::remove_file(&entries[index].1).is_ok() {
            total = total.saturating_sub(entries[index].2);
            count = count.saturating_sub(1);
            removed += 1;
        }
        index += 1;
    }
    Ok(removed)
}

/// Hash candidate file contents in parallel, streaming each file in 64 KiB
/// chunks. Oversized files are represented only by path and size markers (they
/// produce an analysis failure independent of their contents). Deterministic
/// for any worker count.
pub fn hash_candidates(
    candidates: &[(String, PathBuf, u64)],
    max_file_bytes: u64,
    threads: usize,
) -> String {
    let threads = threads.clamp(1, 256).min(candidates.len().max(1));
    let chunk_size = candidates.len().div_ceil(threads).max(1);
    let mut per_file: Vec<[u8; 32]> = Vec::with_capacity(candidates.len());
    let token = crate::cancel::current();
    let work = |chunk: &[(String, PathBuf, u64)]| -> Vec<[u8; 32]> {
        chunk
            .iter()
            .map(|(rel, path, predicted)| {
                if token.as_ref().is_some_and(|t| t.is_cancelled()) {
                    return [0u8; 32];
                }
                let mut h = blake3::Hasher::new();
                let size = fs::symlink_metadata(path)
                    .map(|m| m.len())
                    .unwrap_or(*predicted);
                if size > max_file_bytes {
                    h.update(b"oversized\0");
                    h.update(&size.to_le_bytes());
                    return *h.finalize().as_bytes();
                }
                match fs::File::open(path) {
                    Ok(mut file) => {
                        let mut buf = [0u8; 64 * 1024];
                        let mut total = 0u64;
                        match file.read(&mut buf) {
                            Ok(0) => {
                                h.update(b"empty\0");
                            }
                            Ok(mut n) => {
                                h.update(b"content\0");
                                loop {
                                    h.update(&buf[..n]);
                                    total += n as u64;
                                    match file.read(&mut buf) {
                                        Ok(0) => break,
                                        Ok(n2) => n = n2,
                                        Err(_) => {
                                            h.update(b"read-error\0");
                                            break;
                                        }
                                    }
                                }
                                h.update(&total.to_le_bytes());
                            }
                            Err(_) => {
                                h.update(b"read-error\0");
                            }
                        }
                    }
                    Err(_) => {
                        h.update(b"open-error\0");
                    }
                }
                let _ = rel;
                *h.finalize().as_bytes()
            })
            .collect()
    };
    if threads <= 1 || candidates.len() <= 1 {
        per_file.extend(work(candidates));
    } else {
        let chunks: Vec<&[(String, PathBuf, u64)]> = candidates.chunks(chunk_size).collect();
        let results: Vec<Vec<[u8; 32]>> = std::thread::scope(|scope| {
            let handles: Vec<_> = chunks
                .into_iter()
                .map(|c| {
                    let work = &work;
                    scope.spawn(move || work(c))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("hash worker failed"))
                .collect()
        });
        for part in results {
            per_file.extend(part);
        }
    }
    let mut h = blake3::Hasher::new();
    h.update(b"vibelint-candidate-manifest\0");
    h.update(&(candidates.len() as u64).to_le_bytes());
    for ((rel, _, _), digest) in candidates.iter().zip(per_file.iter()) {
        h.update(&(rel.len() as u64).to_le_bytes());
        h.update(rel.as_bytes());
        h.update(digest);
    }
    h.finalize().to_hex().to_string()
}

/// Immutable syntax facts only. Rebuild resolution and findings on every
/// report miss. A direct-mapped slot collision costs a reparse, never accuracy.
pub struct SyntaxCache {
    dir: PathBuf,
    slots: u64,
}
impl SyntaxCache {
    pub fn open(policy: &CachePolicy) -> Option<Self> {
        if !policy.enabled || policy.max_entries == 0 || policy.max_bytes < 8192 {
            return None;
        }
        let dir = policy.resolved_dir().join("syntax-v1");
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir).ok()?;
        if !fs::symlink_metadata(&dir).ok()?.is_dir() {
            return None;
        }
        Some(Self {
            dir,
            slots: (policy.max_bytes / 8192).min(65536),
        })
    }
}
pub fn parsed<T: Serialize + serde::de::DeserializeOwned>(
    cache: Option<&SyntaxCache>,
    path: &str,
    text: &str,
    parse: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let Some(cache) = cache else { return parse() };
    let mut h = blake3::Hasher::new();
    for field in [
        env!("CARGO_PKG_VERSION"),
        std::any::type_name::<T>(),
        path,
        text,
    ] {
        h.update(&(field.len() as u64).to_le_bytes());
        h.update(field.as_bytes());
    }
    let key = h.finalize();
    let slot = u64::from_le_bytes(key.as_bytes()[..8].try_into().unwrap()) % cache.slots;
    let file = cache.dir.join(format!("{slot:04x}.bin"));
    let load = || -> Option<T> {
        let meta = fs::symlink_metadata(&file).ok()?;
        if !meta.is_file() || meta.len() > 8192 {
            return None;
        }
        let mut buf = Vec::new();
        fs::File::open(&file)
            .ok()?
            .take(8193)
            .read_to_end(&mut buf)
            .ok()?;
        let (check, data) = buf.split_at_checked(32)?;
        if check != blake3::keyed_hash(key.as_bytes(), data).as_bytes() {
            return None;
        }
        let decoded = zstd::bulk::decompress(data, 256 * 1024).ok()?;
        serde_json::from_slice(&decoded).ok()
    };
    if let Some(hit) = load() {
        return Ok(hit);
    }
    let value = parse()?;
    let save = || -> Option<()> {
        let raw = serde_json::to_vec(&value).ok()?;
        if raw.len() > 256 * 1024 {
            return None;
        }
        let data = zstd::bulk::compress(&raw, 1).ok()?;
        if data.len() > 8160 {
            return None;
        }
        let mut tmp = tempfile::NamedTempFile::new_in(&cache.dir).ok()?;
        tmp.write_all(blake3::keyed_hash(key.as_bytes(), &data).as_bytes())
            .ok()?;
        tmp.write_all(&data).ok()?;
        tmp.persist(file).ok()?;
        Some(())
    };
    let _ = save();
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn sample_report() -> Report {
        Report {
            schema_version: crate::pipeline::SCHEMA_VERSION.to_string(),
            tool_version: env!("CARGO_PKG_VERSION").to_string(),
            mode: Mode::Scan,
            base_revision: None,
            coverage: Coverage::default(),
            summary: Summary::default(),
            findings: Vec::new(),
            diagnostics: Vec::new(),
            health: None,
            roast: None,
            projects: Vec::new(),
            generated_summary: None,
            scan_stats: None,
            scope: None,
            comparison: None,
            snippets: Default::default(),
        }
    }

    #[test]
    fn cache_roundtrip_validates_key_and_version() {
        let dir = tempfile::tempdir().unwrap();
        let policy = CachePolicy {
            enabled: true,
            dir: Some(dir.path().to_path_buf()),
            max_bytes: 1024 * 1024,
            max_entries: 4,
        };
        let report = sample_report();
        store(&policy, "abc123", &report).unwrap();
        let loaded = load(&policy, "abc123").expect("cache hit");
        assert_eq!(loaded.tool_version, report.tool_version);
        assert_eq!(loaded.mode, Mode::Scan);
        assert!(load(&policy, "different").is_none());
        // Corrupt entries are ignored (miss), never returned.
        let path = dir.path().join("scan-abc123.json");
        std::fs::write(&path, b"{not json").unwrap();
        assert!(load(&policy, "abc123").is_none());
        let disabled = CachePolicy {
            enabled: false,
            ..policy.clone()
        };
        assert!(load(&disabled, "abc123").is_none());
    }

    #[test]
    fn prune_bounds_entry_count_and_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let policy = CachePolicy {
            enabled: true,
            dir: Some(dir.path().to_path_buf()),
            max_bytes: 1024 * 1024,
            max_entries: 2,
        };
        for i in 0..5 {
            store(&policy, &format!("key{i}"), &sample_report()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        let count = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("scan-"))
            .count();
        assert!(count <= 2, "cache kept {count} entries");
    }

    #[test]
    fn candidate_hashes_change_with_content_and_are_thread_independent() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.ts");
        let b = dir.path().join("b.ts");
        fs::write(&a, "export const a = 1;\n").unwrap();
        fs::write(&b, "export const b = 2;\n").unwrap();
        let list = vec![
            ("a.ts".to_string(), a.clone(), 20u64),
            ("b.ts".to_string(), b.clone(), 20u64),
        ];
        let one = hash_candidates(&list, 1024 * 1024, 1);
        let four = hash_candidates(&list, 1024 * 1024, 4);
        assert_eq!(one, four);
        fs::write(&a, "export const a = 3;\n").unwrap();
        let changed = hash_candidates(&list, 1024 * 1024, 4);
        assert_ne!(one, changed);
        // Oversized markers depend on size and never read content.
        let big = hash_candidates(&list, 4, 2);
        assert_ne!(one, big);
    }
}
