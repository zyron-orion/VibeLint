//! Safe local archive inspection and extraction.
//!
//! Archives are untrusted input. Every entry path is validated before use,
//! links and special files are never materialized, encrypted archives are
//! rejected, and actual decompressed bytes are counted while streaming. The
//! extraction root is a private temporary directory owned by
//! [`ArchiveWorkspace`], so dropping the workspace removes all extracted files.

use crate::cancel;
use crate::progress;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const DEFAULT_ARCHIVE_MAX_FILES: usize = 100_000;
pub const DEFAULT_ARCHIVE_MAX_BYTES: u64 = 1024 * 1024 * 1024;
pub const DEFAULT_ARCHIVE_MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
pub const DEFAULT_ARCHIVE_MAX_RATIO: u64 = 512;
pub const DEFAULT_ARCHIVE_MAX_DEPTH: u32 = 1;
pub const DEFAULT_ARCHIVE_MAX_PATH_CHARS: usize = 1024;
pub const DEFAULT_ARCHIVE_MAX_MEMORY_BYTES: u64 = 256 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;
const STREAM_ALLOWANCE: u64 = 16 * 1024 * 1024;
const RATIO_MIN_SIZE: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ArchiveFormat {
    Zip,
    Tar,
    TarGz,
    TarXz,
    TarBz2,
    TarZst,
    Gzip,
    SevenZ,
    Rar,
}

impl ArchiveFormat {
    pub const fn as_str(self) -> &'static str {
        match self {
            ArchiveFormat::Zip => "zip",
            ArchiveFormat::Tar => "tar",
            ArchiveFormat::TarGz => "tar.gz",
            ArchiveFormat::TarXz => "tar.xz",
            ArchiveFormat::TarBz2 => "tar.bz2",
            ArchiveFormat::TarZst => "tar.zst",
            ArchiveFormat::Gzip => "gzip",
            ArchiveFormat::SevenZ => "7z",
            ArchiveFormat::Rar => "rar",
        }
    }

    pub const fn is_tar(self) -> bool {
        matches!(
            self,
            ArchiveFormat::Tar
                | ArchiveFormat::TarGz
                | ArchiveFormat::TarXz
                | ArchiveFormat::TarBz2
                | ArchiveFormat::TarZst
        )
    }

    pub const fn extractable(self) -> bool {
        !matches!(self, ArchiveFormat::Rar)
    }
}

/// Operator-controlled resource limits. Archive config files cannot relax
/// these limits; only CLI flags or environment variables can.
#[derive(Debug, Clone)]
pub struct ArchiveLimits {
    pub max_files: usize,
    pub max_total_bytes: u64,
    pub max_file_bytes: u64,
    pub max_ratio: u64,
    pub max_depth: u32,
    pub max_path_chars: usize,
    pub max_memory_bytes: u64,
    pub temp_dir: Option<PathBuf>,
}

impl Default for ArchiveLimits {
    fn default() -> Self {
        ArchiveLimits {
            max_files: DEFAULT_ARCHIVE_MAX_FILES,
            max_total_bytes: DEFAULT_ARCHIVE_MAX_BYTES,
            max_file_bytes: DEFAULT_ARCHIVE_MAX_FILE_BYTES,
            max_ratio: DEFAULT_ARCHIVE_MAX_RATIO,
            max_depth: DEFAULT_ARCHIVE_MAX_DEPTH,
            max_path_chars: DEFAULT_ARCHIVE_MAX_PATH_CHARS,
            max_memory_bytes: DEFAULT_ARCHIVE_MAX_MEMORY_BYTES,
            temp_dir: None,
        }
    }
}

impl ArchiveLimits {
    pub fn from_env() -> Self {
        let mut limits = ArchiveLimits::default();
        limits.apply_env();
        limits
    }

    pub fn apply_env(&mut self) {
        if let Some(v) = env_u64("VIBELINT_ARCHIVE_MAX_FILES") {
            self.max_files = v.clamp(1, 10_000_000) as usize;
        }
        if let Some(v) = env_u64("VIBELINT_ARCHIVE_MAX_BYTES") {
            self.max_total_bytes = v.clamp(1, 1 << 42);
        }
        if let Some(v) = env_u64("VIBELINT_ARCHIVE_MAX_FILE_BYTES") {
            self.max_file_bytes = v.clamp(1, 1 << 40);
        }
        if let Some(v) = env_u64("VIBELINT_ARCHIVE_MAX_RATIO") {
            self.max_ratio = v.clamp(1, 100_000);
        }
        if let Some(v) = env_u64("VIBELINT_ARCHIVE_MAX_DEPTH") {
            self.max_depth = v.clamp(0, 8) as u32;
        }
        if let Some(v) = env_u64("VIBELINT_ARCHIVE_MAX_PATH_CHARS") {
            self.max_path_chars = v.clamp(64, 4096) as usize;
        }
        if let Some(v) = env_u64("VIBELINT_ARCHIVE_MAX_MEMORY_MB") {
            self.max_memory_bytes = v.clamp(16, 8192) * 1024 * 1024;
        }
        if let Some(v) = std::env::var_os("VIBELINT_ARCHIVE_TEMP_DIR") {
            if !v.is_empty() {
                self.temp_dir = Some(PathBuf::from(v));
            }
        }
    }
}

fn env_u64(name: &str) -> Option<u64> {
    std::env::var(name).ok()?.trim().parse::<u64>().ok()
}

#[derive(Debug)]
pub enum ArchiveError {
    Invalid(String),
    Corrupted(String),
    Encrypted(String),
    Unsupported(String),
    Limit(String),
    Unsafe(String),
    Empty,
    Io(String),
    Cancelled,
}

impl ArchiveError {
    pub fn code(&self) -> &'static str {
        match self {
            ArchiveError::Invalid(_) => "invalid",
            ArchiveError::Corrupted(_) => "corrupted",
            ArchiveError::Encrypted(_) => "encrypted",
            ArchiveError::Unsupported(_) => "unsupported",
            ArchiveError::Limit(_) => "limit",
            ArchiveError::Unsafe(_) => "unsafe",
            ArchiveError::Empty => "empty",
            ArchiveError::Io(_) => "io",
            ArchiveError::Cancelled => "cancelled",
        }
    }
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArchiveError::Invalid(m) => write!(f, "invalid archive: {m}"),
            ArchiveError::Corrupted(m) => write!(f, "corrupted archive: {m}"),
            ArchiveError::Encrypted(m) => write!(f, "password-protected archive: {m}"),
            ArchiveError::Unsupported(m) => write!(f, "unsupported archive feature: {m}"),
            ArchiveError::Limit(m) => write!(f, "archive resource limit: {m}"),
            ArchiveError::Unsafe(m) => write!(f, "unsafe archive entry: {m}"),
            ArchiveError::Empty => write!(f, "archive is empty"),
            ArchiveError::Io(m) => write!(f, "archive I/O error: {m}"),
            ArchiveError::Cancelled => write!(f, "archive processing cancelled"),
        }
    }
}

impl std::error::Error for ArchiveError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArchiveSkip {
    pub path: String,
    pub reason: String,
}

/// Preview metadata. Uncompressed sizes come from archive headers during
/// inspection and are explicitly estimates until extraction verifies them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArchiveInfo {
    pub archive_name: String,
    pub format: String,
    pub compressed_size: u64,
    pub uncompressed_size: Option<u64>,
    pub uncompressed_is_estimate: bool,
    pub files: u64,
    pub directories: u64,
    pub languages: BTreeMap<String, u32>,
    pub project_roots: Vec<String>,
    pub skipped_entries: u64,
    pub warnings: Vec<String>,
}

/// Owns an isolated extracted workspace. Dropping it deletes the temporary
/// tree; extracted paths are never exposed in reports.
#[derive(Debug)]
pub struct ArchiveWorkspace {
    base: tempfile::TempDir,
    extracted_root: PathBuf,
    temp_root: PathBuf,
    info: ArchiveInfo,
    skipped: Vec<ArchiveSkip>,
    archive_path: PathBuf,
}

impl ArchiveWorkspace {
    pub fn root(&self) -> &Path {
        &self.extracted_root
    }

    pub fn info(&self) -> &ArchiveInfo {
        &self.info
    }

    pub fn skipped(&self) -> &[ArchiveSkip] {
        &self.skipped
    }

    pub fn archive_path(&self) -> &Path {
        &self.archive_path
    }

    /// Explicit cleanup before reporting completion.
    pub fn cleanup(self) -> Result<(), ArchiveError> {
        self.base
            .close()
            .map_err(|e| ArchiveError::Io(format!("could not remove temporary files: {e}")))
    }

    pub fn temp_root(&self) -> &Path {
        &self.temp_root
    }
}

fn temp_parent(limits: &ArchiveLimits) -> Result<PathBuf, ArchiveError> {
    let parent = limits.temp_dir.clone().unwrap_or_else(std::env::temp_dir);
    if !parent.is_dir() {
        return Err(ArchiveError::Io(format!(
            "temporary directory is not available: {}",
            parent.display()
        )));
    }
    Ok(parent)
}

fn extended_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if s.starts_with(r"\\?\") || s.starts_with(r"\\.\") {
            path.to_path_buf()
        } else if path.is_absolute() {
            PathBuf::from(format!(r"\\?\{}", s))
        } else {
            path.to_path_buf()
        }
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

fn read_prefix(path: &Path, max: usize) -> Result<Vec<u8>, ArchiveError> {
    let mut file = File::open(path).map_err(|e| io_err(path, e))?;
    let mut buf = vec![0u8; max];
    let mut used = 0usize;
    loop {
        if used == max {
            break;
        }
        let n = file.read(&mut buf[used..]).map_err(|e| io_err(path, e))?;
        if n == 0 {
            break;
        }
        used += n;
    }
    buf.truncate(used);
    Ok(buf)
}

fn io_err(path: &Path, e: io::Error) -> ArchiveError {
    match e.kind() {
        io::ErrorKind::PermissionDenied => ArchiveError::Io(format!(
            "permission denied while accessing {}",
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
        )),
        _ => ArchiveError::Io(e.to_string()),
    }
}

fn signature_tar(bytes: &[u8]) -> bool {
    if bytes.len() >= 512 {
        let all_zero = bytes[..512].iter().all(|&b| b == 0);
        if all_zero {
            return false;
        }
        if &bytes[257..262] == b"ustar" {
            return true;
        }
        if let Ok(given) = std::str::from_utf8(&bytes[148..156]) {
            let digits = given.trim_matches(|c: char| c == '\0' || c == ' ');
            if let Ok(expected) = u64::from_str_radix(digits, 8) {
                let mut sum = 0u64;
                for (i, &b) in bytes[..512].iter().enumerate() {
                    sum += if (148..156).contains(&i) { b' ' } else { b } as u64;
                }
                return sum == expected;
            }
        }
    }
    false
}

fn looks_like_tar_decoded(path: &Path, decoder: Box<dyn Read>) -> bool {
    let mut head = [0u8; 512];
    let mut dec = decoder.take(512);
    let mut used = 0usize;
    while used < 512 {
        match dec.read(&mut head[used..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => used += n,
        }
    }
    if signature_tar(&head[..used]) {
        return true;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    name.ends_with(".tar.gz") || name.ends_with(".tgz")
}

fn detect_format(path: &Path, _limits: &ArchiveLimits) -> Result<ArchiveFormat, ArchiveError> {
    let head = read_prefix(path, 512)?;
    if head.is_empty() {
        return Err(ArchiveError::Empty);
    }
    if head.starts_with(b"PK\x03\x04")
        || head.starts_with(b"PK\x05\x06")
        || head.starts_with(b"PK\x07\x08")
    {
        return Ok(ArchiveFormat::Zip);
    }
    if head.starts_with(b"7z\xbc\xaf'\x1c") {
        return Ok(ArchiveFormat::SevenZ);
    }
    if head.starts_with(b"Rar!\x1a\x07") {
        return Ok(ArchiveFormat::Rar);
    }
    if head.starts_with(&[0x1f, 0x8b]) {
        let file = File::open(path).map_err(|e| io_err(path, e))?;
        let decoder: Box<dyn Read> = Box::new(flate2::read::MultiGzDecoder::new(file));
        return if looks_like_tar_decoded(path, decoder) {
            Ok(ArchiveFormat::TarGz)
        } else {
            Ok(ArchiveFormat::Gzip)
        };
    }
    if head.starts_with(b"BZh") {
        let file = File::open(path).map_err(|e| io_err(path, e))?;
        let decoder: Box<dyn Read> = Box::new(bzip2::read::MultiBzDecoder::new(file));
        return if looks_like_tar_decoded(path, decoder) {
            Ok(ArchiveFormat::TarBz2)
        } else {
            Err(ArchiveError::Invalid(
                "bzip2 stream is not a TAR archive (standalone .bz2 is not supported)".into(),
            ))
        };
    }
    if head.starts_with(&[0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00]) {
        let file = File::open(path).map_err(|e| io_err(path, e))?;
        let decoder: Box<dyn Read> = Box::new(xz2::read::XzDecoder::new_multi_decoder(file));
        return if looks_like_tar_decoded(path, decoder) {
            Ok(ArchiveFormat::TarXz)
        } else {
            Err(ArchiveError::Invalid(
                "xz stream is not a TAR archive (standalone .xz is not supported)".into(),
            ))
        };
    }
    if head.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        let file = File::open(path).map_err(|e| io_err(path, e))?;
        let decoder: Box<dyn Read> = match zstd::stream::read::Decoder::new(file) {
            Ok(dec) => Box::new(dec),
            Err(e) => return Err(ArchiveError::Invalid(format!("invalid zstd stream: {e}"))),
        };
        return if looks_like_tar_decoded(path, decoder) {
            Ok(ArchiveFormat::TarZst)
        } else {
            Err(ArchiveError::Invalid(
                "zstd stream is not a TAR archive (standalone .zst is not supported)".into(),
            ))
        };
    }
    if signature_tar(&head) {
        return Ok(ArchiveFormat::Tar);
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name.ends_with(".tar") {
        return Ok(ArchiveFormat::Tar);
    }
    Err(ArchiveError::Invalid(
        "file signature does not match a supported archive format".into(),
    ))
}

pub fn is_archive_path(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let limits = ArchiveLimits::default();
    detect_format(path, &limits).is_ok()
}

fn manifest_kind(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "cargo.toml"
            | "package.json"
            | "pnpm-workspace.yaml"
            | "turbo.json"
            | "nx.json"
            | "go.mod"
            | "go.work"
            | "pyproject.toml"
            | "requirements.txt"
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
            | "settings.gradle"
            | "settings.gradle.kts"
            | "composer.json"
            | "cmakelists.txt"
            | "pubspec.yaml"
    ) || lower.ends_with(".csproj")
        || lower.ends_with(".sln")
}

fn add_meta_path(
    rel: &str,
    is_dir: bool,
    languages: &mut BTreeMap<String, u32>,
    roots: &mut BTreeSet<String>,
) {
    let parts: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return;
    }
    let name = *parts.last().unwrap_or(&"");
    if !is_dir && manifest_kind(name) {
        let root = parts[..parts.len() - 1].join("/");
        roots.insert(if root.is_empty() {
            ".".to_string()
        } else {
            root
        });
    }
    if is_dir {
        return;
    }
    let language = crate::discover::detect_language_name(rel);
    if !matches!(language, "other" | "data") {
        *languages.entry(language.to_string()).or_insert(0) += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn finish_info(
    archive_name: String,
    format: ArchiveFormat,
    compressed_size: u64,
    files: u64,
    directories: u64,
    declared_bytes: u64,
    estimate: bool,
    languages: BTreeMap<String, u32>,
    roots: BTreeSet<String>,
    skipped: u64,
    warnings: Vec<String>,
) -> ArchiveInfo {
    ArchiveInfo {
        archive_name,
        format: format.as_str().to_string(),
        compressed_size,
        uncompressed_size: Some(declared_bytes),
        uncompressed_is_estimate: estimate,
        files,
        directories,
        languages,
        project_roots: roots.into_iter().collect(),
        skipped_entries: skipped,
        warnings,
    }
}

fn validate_limits(limits: &ArchiveLimits) -> Result<(), ArchiveError> {
    if limits.max_files == 0 || limits.max_total_bytes == 0 || limits.max_file_bytes == 0 {
        return Err(ArchiveError::Limit(
            "archive limits must be greater than zero".into(),
        ));
    }
    Ok(())
}

/// Inspect an archive without materializing user files. Declared sizes are
/// untrusted metadata and are labelled as estimates.
pub fn inspect_archive(path: &Path, limits: &ArchiveLimits) -> Result<ArchiveInfo, ArchiveError> {
    validate_limits(limits)?;
    let archive_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "archive".to_string());
    let compressed_size = fs::metadata(path).map_err(|e| io_err(path, e))?.len();
    let format = detect_format(path, limits)?;
    match format {
        ArchiveFormat::Rar => Err(ArchiveError::Unsupported(
            "RAR archives are detected but extraction is not supported; convert to ZIP or extract manually"
                .into(),
        )),
        ArchiveFormat::Zip => inspect_zip(path, archive_name, format, compressed_size, limits),
        ArchiveFormat::SevenZ => inspect_7z(path, archive_name, format, compressed_size, limits),
        ArchiveFormat::Gzip => inspect_single_gzip(path, archive_name, format, compressed_size),
        _ => inspect_tar(path, format, archive_name, compressed_size, limits),
    }
}

/// Raw central-directory record. `zip` (IndexMap based) keeps only one value
/// per file name, silently replacing earlier duplicate entries, so duplicate
/// detection and first-wins filtering happen on this raw record list first.
#[derive(Debug, Clone)]
struct RawZipEntry {
    header: [u8; 46],
    name: Vec<u8>,
    extra: Vec<u8>,
    comment: Vec<u8>,
    uncompressed: u64,
    compressed: u64,
    local_offset: u64,
}

struct OpenedZip {
    archive: zip::ZipArchive<File>,
    _temp: Option<tempfile::NamedTempFile>,
    duplicates: Vec<String>,
    total_entries: usize,
}

fn read_at(file: &mut File, offset: u64, buf: &mut [u8]) -> Result<(), ArchiveError> {
    file.seek(SeekFrom::Start(offset))
        .and_then(|_| file.read_exact(buf))
        .map_err(|e| ArchiveError::Corrupted(format!("could not read ZIP structure: {e}")))
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn u64_at(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([
        b[o],
        b[o + 1],
        b[o + 2],
        b[o + 3],
        b[o + 4],
        b[o + 5],
        b[o + 6],
        b[o + 7],
    ])
}

fn zip64_extra_values(extra: &[u8], need: [bool; 4]) -> Result<[Option<u64>; 4], ArchiveError> {
    let mut out = [None; 4];
    let mut pos = 0usize;
    while pos + 4 <= extra.len() {
        let id = u16_at(extra, pos);
        let len = u16_at(extra, pos + 2) as usize;
        let start = pos + 4;
        let end = start
            .checked_add(len)
            .filter(|e| *e <= extra.len())
            .ok_or_else(|| ArchiveError::Corrupted("malformed ZIP extra field".into()))?;
        if id == 0x0001 {
            let mut p = start;
            for (i, wanted) in need.iter().enumerate() {
                if !wanted {
                    continue;
                }
                let width = if i == 3 { 4 } else { 8 };
                if p + width > end {
                    return Err(ArchiveError::Corrupted(
                        "truncated ZIP64 extra field".into(),
                    ));
                }
                let value = if width == 8 {
                    u64_at(extra, p)
                } else {
                    u32_at(extra, p) as u64
                };
                out[i] = Some(value);
                p += width;
            }
        }
        pos = end;
    }
    Ok(out)
}

fn parse_zip_central(file: &mut File, file_len: u64) -> Result<Vec<RawZipEntry>, ArchiveError> {
    if file_len < 22 {
        return Err(ArchiveError::Corrupted("ZIP is too short".into()));
    }
    let tail_len = file_len.min(22 + 65_535 + 20 + 56) as usize;
    let mut tail = vec![0u8; tail_len];
    read_at(file, file_len - tail_len as u64, &mut tail)?;
    let mut eocd = None;
    if tail.len() >= 22 {
        for pos in (0..=tail.len() - 22).rev() {
            if &tail[pos..pos + 4] == b"PK\x05\x06" {
                let comment_len = u16_at(&tail, pos + 20) as usize;
                if pos + 22 + comment_len == tail.len() {
                    eocd = Some(pos);
                    break;
                }
            }
        }
    }
    let eocd = eocd.ok_or_else(|| ArchiveError::Corrupted("ZIP end record not found".into()))?;
    let mut total = u16_at(&tail, eocd + 10) as u64;
    let mut cd_size = u32_at(&tail, eocd + 12) as u64;
    let mut cd_offset = u32_at(&tail, eocd + 16) as u64;
    let disk = u16_at(&tail, eocd + 4);
    let cd_disk = u16_at(&tail, eocd + 6);
    if disk != 0 || cd_disk != 0 {
        return Err(ArchiveError::Unsupported(
            "multi-disk ZIP archives are not supported".into(),
        ));
    }
    if total == 0xffff || cd_size == 0xffff_ffff || cd_offset == 0xffff_ffff {
        let loc_pos = eocd
            .checked_sub(20)
            .filter(|p| &tail[*p..*p + 4] == b"PK\x06\x07")
            .ok_or_else(|| ArchiveError::Corrupted("ZIP64 locator not found".into()))?;
        let z64_offset = u64_at(&tail, loc_pos + 8);
        let mut record = [0u8; 56];
        read_at(file, z64_offset, &mut record)?;
        if &record[..4] != b"PK\x06\x06" {
            return Err(ArchiveError::Corrupted("invalid ZIP64 end record".into()));
        }
        total = u64_at(&record, 32);
        cd_size = u64_at(&record, 40);
        cd_offset = u64_at(&record, 48);
    }
    if total > 10_000_000 {
        return Err(ArchiveError::Limit(format!("ZIP declares {total} entries")));
    }
    if cd_size > 512 * 1024 * 1024 || cd_offset.saturating_add(cd_size) > file_len {
        return Err(ArchiveError::Corrupted(
            "ZIP central directory lies outside the file".into(),
        ));
    }
    let mut central = vec![0u8; cd_size as usize];
    read_at(file, cd_offset, &mut central)?;
    let mut entries = Vec::with_capacity(total.min(100_000) as usize);
    let mut pos = 0usize;
    for _ in 0..total {
        if pos + 46 > central.len() || &central[pos..pos + 4] != b"PK\x01\x02" {
            return Err(ArchiveError::Corrupted(
                "truncated ZIP central directory".into(),
            ));
        }
        let mut header = [0u8; 46];
        header.copy_from_slice(&central[pos..pos + 46]);
        let flags = u16_at(&header, 8);
        let comp32 = u32_at(&header, 20);
        let uncomp32 = u32_at(&header, 24);
        let name_len = u16_at(&header, 28) as usize;
        let extra_len = u16_at(&header, 30) as usize;
        let comment_len = u16_at(&header, 32) as usize;
        let disk_start = u16_at(&header, 34);
        let off32 = u32_at(&header, 42);
        let end = pos + 46 + name_len + extra_len + comment_len;
        if end > central.len() {
            return Err(ArchiveError::Corrupted(
                "ZIP central directory entry is truncated".into(),
            ));
        }
        let name = central[pos + 46..pos + 46 + name_len].to_vec();
        let extra = central[pos + 46 + name_len..pos + 46 + name_len + extra_len].to_vec();
        let comment = central[pos + 46 + name_len + extra_len..end].to_vec();
        let need = [
            uncomp32 == 0xffff_ffff,
            comp32 == 0xffff_ffff,
            off32 == 0xffff_ffff,
            disk_start == 0xffff,
        ];
        let z64 = if need.iter().any(|v| *v) {
            zip64_extra_values(&extra, need)?
        } else {
            [None; 4]
        };
        let uncompressed = z64[0].unwrap_or(uncomp32 as u64);
        let compressed = z64[1].unwrap_or(comp32 as u64);
        let local_offset = z64[2].unwrap_or(off32 as u64);
        let disk = z64[3].map(|v| v as u16).unwrap_or(disk_start);
        if disk != 0 {
            return Err(ArchiveError::Unsupported(
                "multi-disk ZIP archives are not supported".into(),
            ));
        }
        if (flags & 0x0001) != 0 {
            // Keep the flag in the copied record; the caller's encrypted check
            // rejects it before extraction.
        }
        entries.push(RawZipEntry {
            header,
            name,
            extra,
            comment,
            uncompressed,
            compressed,
            local_offset,
        });
        pos = end;
    }
    Ok(entries)
}

fn zip_entry_display_name(raw: &[u8], flags: u16) -> String {
    if flags & 0x0800 != 0 {
        String::from_utf8_lossy(raw).into_owned()
    } else {
        // ASCII (the common case for duplicate attacks) is identical in CP437.
        // Non-ASCII legacy names fall back to lossy UTF-8 for diagnostics.
        String::from_utf8_lossy(raw).into_owned()
    }
}

fn encode_central(entry: &RawZipEntry, new_offset: u64) -> Result<Vec<u8>, ArchiveError> {
    let mut header = entry.header;
    let mut z64_values: Vec<u64> = Vec::new();
    let mut z64_need = [false; 4];
    if entry.uncompressed > u32::MAX as u64 {
        header[24..28].copy_from_slice(&0xffff_ffffu32.to_le_bytes());
        z64_need[0] = true;
        z64_values.push(entry.uncompressed);
    } else {
        header[24..28].copy_from_slice(&(entry.uncompressed as u32).to_le_bytes());
    }
    if entry.compressed > u32::MAX as u64 {
        header[20..24].copy_from_slice(&0xffff_ffffu32.to_le_bytes());
        z64_need[1] = true;
        z64_values.push(entry.compressed);
    } else {
        header[20..24].copy_from_slice(&(entry.compressed as u32).to_le_bytes());
    }
    if new_offset > u32::MAX as u64 {
        header[42..46].copy_from_slice(&0xffff_ffffu32.to_le_bytes());
        z64_need[2] = true;
        z64_values.push(new_offset);
    } else {
        header[42..46].copy_from_slice(&(new_offset as u32).to_le_bytes());
    }
    let _ = z64_need;
    let mut extra = Vec::new();
    if !z64_values.is_empty() {
        let size = (z64_values.len() * 8) as u16;
        extra.extend_from_slice(&0x0001u16.to_le_bytes());
        extra.extend_from_slice(&size.to_le_bytes());
        for v in &z64_values {
            extra.extend_from_slice(&v.to_le_bytes());
        }
    }
    // Preserve every non-ZIP64 extra field.
    let mut p = 0usize;
    while p + 4 <= entry.extra.len() {
        let id = u16_at(&entry.extra, p);
        let len = u16_at(&entry.extra, p + 2) as usize;
        let end = p + 4 + len;
        if end > entry.extra.len() {
            break;
        }
        if id != 0x0001 {
            extra.extend_from_slice(&entry.extra[p..end]);
        }
        p = end;
    }
    header[30..32].copy_from_slice(&(extra.len() as u16).to_le_bytes());
    let mut out = Vec::with_capacity(46 + entry.name.len() + extra.len() + entry.comment.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&entry.name);
    out.extend_from_slice(&extra);
    out.extend_from_slice(&entry.comment);
    Ok(out)
}

fn open_zip(path: &Path, limits: &ArchiveLimits) -> Result<OpenedZip, ArchiveError> {
    let mut file = File::open(path).map_err(|e| io_err(path, e))?;
    let file_len = file.metadata().map_err(|e| io_err(path, e))?.len();
    let entries = parse_zip_central(&mut file, file_len)?;
    if entries.len() > limits.max_files {
        return Err(ArchiveError::Limit(format!(
            "archive declares {} entries, above the limit of {}",
            entries.len(),
            limits.max_files
        )));
    }
    let mut seen = HashSet::new();
    let mut duplicates = Vec::new();
    let mut keep = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let raw = zip_entry_display_name(&entry.name, u16_at(&entry.header, 8));
        // Validate every raw name (including entries later skipped as
        // duplicates) so unsafe archives cannot hide behind duplicates.
        let normalized = normalize_archive_path(&raw, limits)?;
        let key_src = normalized.unwrap_or(raw);
        let key = if cfg!(windows) {
            key_src.to_ascii_lowercase()
        } else {
            key_src.clone()
        };
        if seen.insert(key) {
            keep.push(i);
        } else {
            duplicates.push(key_src);
        }
    }
    let total_entries = entries.len();
    if duplicates.is_empty() {
        let archive = zip::ZipArchive::new(file).map_err(map_zip_err)?;
        return Ok(OpenedZip {
            archive,
            _temp: None,
            duplicates,
            total_entries,
        });
    }

    // Build a sanitized copy containing only the first occurrence of each
    // path, preserving the original compressed streams byte-for-byte.
    let temp = tempfile::Builder::new()
        .prefix("vibelint-zip-")
        .tempfile_in(temp_parent(limits)?)
        .map_err(|e| ArchiveError::Io(format!("could not create ZIP staging file: {e}")))?;
    let mut out_file = temp.reopen().map_err(|e| ArchiveError::Io(e.to_string()))?;
    let mut out = BufWriter::new(&mut out_file);
    let mut central = Vec::new();
    let mut any_zip64 = false;
    for idx in keep {
        let entry = &entries[idx];
        let new_offset = out
            .stream_position()
            .map_err(|e| ArchiveError::Io(e.to_string()))?;
        if new_offset > u32::MAX as u64
            || entry.compressed > u32::MAX as u64
            || entry.uncompressed > u32::MAX as u64
        {
            any_zip64 = true;
        }
        let mut local = [0u8; 30];
        read_at(&mut file, entry.local_offset, &mut local)?;
        if &local[..4] != b"PK\x03\x04" {
            return Err(ArchiveError::Corrupted(
                "ZIP local header is missing at the declared offset".into(),
            ));
        }
        let local_name_len = u16_at(&local, 26) as usize;
        let local_extra_len = u16_at(&local, 28) as usize;
        let header_and_name = 30usize + local_name_len + local_extra_len;
        out.write_all(&local)
            .map_err(|e| ArchiveError::Io(e.to_string()))?;
        let mut hdr_rest = vec![0u8; header_and_name - 30];
        read_at(&mut file, entry.local_offset + 30, &mut hdr_rest)?;
        out.write_all(&hdr_rest)
            .map_err(|e| ArchiveError::Io(e.to_string()))?;
        let mut left = entry.compressed;
        let mut buf = [0u8; CHUNK];
        let mut src_pos = entry.local_offset + header_and_name as u64;
        while left > 0 {
            let want = (left as usize).min(buf.len());
            read_at(&mut file, src_pos, &mut buf[..want])?;
            out.write_all(&buf[..want])
                .map_err(|e| ArchiveError::Io(e.to_string()))?;
            src_pos += want as u64;
            left -= want as u64;
        }
        central.extend_from_slice(&encode_central(entry, new_offset)?);
    }
    out.flush().map_err(|e| ArchiveError::Io(e.to_string()))?;
    let cd_offset = out
        .stream_position()
        .map_err(|e| ArchiveError::Io(e.to_string()))?;
    let cd_size = central.len() as u64;
    out.write_all(&central)
        .map_err(|e| ArchiveError::Io(e.to_string()))?;
    let kept = entries.len() - duplicates.len();
    if any_zip64
        || cd_offset > u32::MAX as u64
        || cd_size > u32::MAX as u64
        || kept > u16::MAX as usize
    {
        let z64_offset = out
            .stream_position()
            .map_err(|e| ArchiveError::Io(e.to_string()))?;
        let mut z64 = [0u8; 56];
        z64[..4].copy_from_slice(b"PK\x06\x06");
        z64[4..12].copy_from_slice(&44u64.to_le_bytes());
        z64[12..14].copy_from_slice(&45u16.to_le_bytes());
        z64[14..16].copy_from_slice(&45u16.to_le_bytes());
        z64[24..32].copy_from_slice(&(kept as u64).to_le_bytes());
        z64[32..40].copy_from_slice(&(kept as u64).to_le_bytes());
        z64[40..48].copy_from_slice(&cd_size.to_le_bytes());
        z64[48..56].copy_from_slice(&cd_offset.to_le_bytes());
        out.write_all(&z64)
            .map_err(|e| ArchiveError::Io(e.to_string()))?;
        let mut loc = [0u8; 20];
        loc[..4].copy_from_slice(b"PK\x06\x07");
        loc[8..16].copy_from_slice(&z64_offset.to_le_bytes());
        loc[16..20].copy_from_slice(&1u32.to_le_bytes());
        out.write_all(&loc)
            .map_err(|e| ArchiveError::Io(e.to_string()))?;
    }
    let mut eocd = [0u8; 22];
    eocd[..4].copy_from_slice(b"PK\x05\x06");
    let count16 = (kept as u64).min(u16::MAX as u64) as u16;
    eocd[8..10].copy_from_slice(&count16.to_le_bytes());
    eocd[10..12].copy_from_slice(&count16.to_le_bytes());
    eocd[12..16].copy_from_slice(&(cd_size.min(u32::MAX as u64) as u32).to_le_bytes());
    eocd[16..20].copy_from_slice(&(cd_offset.min(u32::MAX as u64) as u32).to_le_bytes());
    out.write_all(&eocd)
        .map_err(|e| ArchiveError::Io(e.to_string()))?;
    out.flush().map_err(|e| ArchiveError::Io(e.to_string()))?;
    drop(out);
    drop(out_file);
    let archive_file = temp.reopen().map_err(|e| ArchiveError::Io(e.to_string()))?;
    let archive = zip::ZipArchive::new(archive_file).map_err(map_zip_err)?;
    Ok(OpenedZip {
        archive,
        _temp: Some(temp),
        duplicates,
        total_entries,
    })
}

fn inspect_zip(
    path: &Path,
    archive_name: String,
    format: ArchiveFormat,
    compressed_size: u64,
    limits: &ArchiveLimits,
) -> Result<ArchiveInfo, ArchiveError> {
    let opened = open_zip(path, limits)?;
    let OpenedZip {
        mut archive,
        _temp,
        duplicates,
        total_entries,
    } = opened;
    if total_entries > limits.max_files {
        return Err(ArchiveError::Limit(format!(
            "archive declares {total_entries} entries, above the limit of {}",
            limits.max_files
        )));
    }
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut total = 0u64;
    let mut languages = BTreeMap::new();
    let mut roots = BTreeSet::new();
    let mut warnings: Vec<String> = duplicates
        .iter()
        .map(|name| format!("duplicate archive entry skipped: {name}"))
        .collect();
    let mut skipped = duplicates.len() as u64;
    let mut seen = HashSet::new();
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(map_zip_err)?;
        if entry.encrypted() {
            return Err(ArchiveError::Encrypted(
                "ZIP entries are encrypted; passwords are not supported".into(),
            ));
        }
        let raw = entry.name().map_err(map_zip_err)?.into_owned();
        let rel = match normalize_archive_path(&raw, limits) {
            Ok(Some(p)) => p,
            Ok(None) => continue,
            Err(e) => return Err(e),
        };
        if !claim_path(&mut seen, &rel) {
            skipped += 1;
            warnings.push(format!("duplicate archive entry skipped: {rel}"));
            continue;
        }
        if entry.is_dir() {
            dirs += 1;
            add_meta_path(&rel, true, &mut languages, &mut roots);
            continue;
        }
        if !zip_entry_regular(&entry) {
            skipped += 1;
            warnings.push(format!("non-regular ZIP entry skipped: {rel}"));
            continue;
        }
        files += 1;
        total = total
            .checked_add(entry.size())
            .ok_or_else(|| ArchiveError::Limit("declared size overflow".into()))?;
        if total > limits.max_total_bytes {
            return Err(ArchiveError::Limit(format!(
                "declared uncompressed size exceeds {} bytes",
                limits.max_total_bytes
            )));
        }
        add_meta_path(&rel, false, &mut languages, &mut roots);
    }
    Ok(finish_info(
        archive_name,
        format,
        compressed_size,
        files,
        dirs,
        total,
        true,
        languages,
        roots,
        skipped,
        warnings,
    ))
}

fn zip_entry_regular(entry: &zip::read::ZipFile<'_, File>) -> bool {
    if entry.is_symlink() {
        return false;
    }
    match entry.unix_mode() {
        Some(mode) => {
            let kind = mode & 0o170000;
            kind == 0 || kind == 0o100000
        }
        None => true,
    }
}

fn inspect_7z(
    path: &Path,
    archive_name: String,
    format: ArchiveFormat,
    compressed_size: u64,
    limits: &ArchiveLimits,
) -> Result<ArchiveInfo, ArchiveError> {
    let file = File::open(path).map_err(|e| io_err(path, e))?;
    let mem_kb = (limits.max_memory_bytes / 1024).clamp(4096, 1024 * 1024) as usize;
    let reader = sevenz_rust2::ArchiveReader::new_with_memory_limit(
        file,
        sevenz_rust2::Password::empty(),
        mem_kb,
    )
    .map_err(map_7z_err)?;
    let archive = reader.archive();
    if archive.files.len() > limits.max_files {
        return Err(ArchiveError::Limit(format!(
            "archive declares {} entries, above the limit of {}",
            archive.files.len(),
            limits.max_files
        )));
    }
    for i in 0..archive.files.len() {
        if archive.is_file_encrypted(i) {
            return Err(ArchiveError::Encrypted(
                "7z entries are encrypted; passwords are not supported".into(),
            ));
        }
    }
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut total = 0u64;
    let mut languages = BTreeMap::new();
    let mut roots = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut skipped = 0u64;
    let mut seen = HashSet::new();
    for entry in &archive.files {
        let rel = match normalize_archive_path(&entry.name, limits) {
            Ok(Some(p)) => p,
            Ok(None) => continue,
            Err(e) => return Err(e),
        };
        if !claim_path(&mut seen, &rel) {
            skipped += 1;
            warnings.push(format!("duplicate archive entry skipped: {rel}"));
            continue;
        }
        if entry.is_directory() {
            dirs += 1;
            add_meta_path(&rel, true, &mut languages, &mut roots);
            continue;
        }
        if entry.is_anti_item() {
            skipped += 1;
            warnings.push(format!("anti-item 7z entry skipped: {rel}"));
            continue;
        }
        files += 1;
        total = total
            .checked_add(entry.size())
            .ok_or_else(|| ArchiveError::Limit("declared size overflow".into()))?;
        if total > limits.max_total_bytes {
            return Err(ArchiveError::Limit(format!(
                "declared uncompressed size exceeds {} bytes",
                limits.max_total_bytes
            )));
        }
        add_meta_path(&rel, false, &mut languages, &mut roots);
    }
    Ok(finish_info(
        archive_name,
        format,
        compressed_size,
        files,
        dirs,
        total,
        true,
        languages,
        roots,
        skipped,
        warnings,
    ))
}

fn inspect_single_gzip(
    path: &Path,
    archive_name: String,
    format: ArchiveFormat,
    compressed_size: u64,
) -> Result<ArchiveInfo, ArchiveError> {
    let name = gzip_entry_name(&archive_name);
    let is_dir = false;
    let mut languages = BTreeMap::new();
    let mut roots = BTreeSet::new();
    add_meta_path(&name, is_dir, &mut languages, &mut roots);
    // Gzip stores ISIZE modulo 2^32 in the final four bytes. Treat as estimate.
    let mut estimate = None;
    if compressed_size >= 4 {
        let mut file = File::open(path).map_err(|e| io_err(path, e))?;
        use std::io::{Seek, SeekFrom};
        if file.seek(SeekFrom::End(-4)).is_ok() {
            let mut b = [0u8; 4];
            if file.read_exact(&mut b).is_ok() {
                estimate = Some(u32::from_le_bytes(b) as u64);
            }
        }
    }
    Ok(ArchiveInfo {
        archive_name,
        format: format.as_str().to_string(),
        compressed_size,
        uncompressed_size: estimate,
        uncompressed_is_estimate: true,
        files: 1,
        directories: 0,
        languages,
        project_roots: roots.into_iter().collect(),
        skipped_entries: 0,
        warnings: vec![
            "gzip is a single-file stream; extracted size shown from footer metadata".into(),
        ],
    })
}

fn inspect_tar(
    path: &Path,
    format: ArchiveFormat,
    archive_name: String,
    compressed_size: u64,
    limits: &ArchiveLimits,
) -> Result<ArchiveInfo, ArchiveError> {
    let stream_limit = stream_budget(limits, compressed_size, format);
    let exceeded = Arc::new(AtomicBool::new(false));
    let reader = open_tar_reader(path, format, stream_limit, exceeded.clone())?;
    let mut tar = tar::Archive::new(reader);
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut total = 0u64;
    let mut languages = BTreeMap::new();
    let mut roots = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut skipped = 0u64;
    let mut seen = HashSet::new();
    let mut count_entries = 0u64;
    let entries = tar.entries().map_err(|e| map_tar_io(e, &exceeded))?;
    for entry in entries {
        if cancel::requested() {
            return Err(ArchiveError::Cancelled);
        }
        let entry = entry.map_err(|e| map_tar_io(e, &exceeded))?;
        count_entries += 1;
        if count_entries as usize > limits.max_files {
            return Err(ArchiveError::Limit(format!(
                "archive declares more than {} entries",
                limits.max_files
            )));
        }
        let bytes = entry.path_bytes();
        let raw = String::from_utf8_lossy(&bytes).into_owned();
        let rel = match normalize_archive_path(&raw, limits) {
            Ok(Some(p)) => p,
            Ok(None) => continue,
            Err(e) => return Err(e),
        };
        if !claim_path(&mut seen, &rel) {
            skipped += 1;
            warnings.push(format!("duplicate archive entry skipped: {rel}"));
            continue;
        }
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            dirs += 1;
            add_meta_path(&rel, true, &mut languages, &mut roots);
            continue;
        }
        if !kind.is_file() {
            skipped += 1;
            let reason = if kind.is_symlink() || kind.is_hard_link() {
                "link entry skipped"
            } else if kind.is_fifo() || kind.is_character_special() || kind.is_block_special() {
                "special file entry skipped"
            } else {
                "non-regular TAR entry skipped"
            };
            warnings.push(format!("{reason}: {rel}"));
            continue;
        }
        files += 1;
        let size = entry.header().size().map_err(|e| {
            ArchiveError::Corrupted(format!("invalid TAR entry size for {rel}: {e}"))
        })?;
        total = total
            .checked_add(size)
            .ok_or_else(|| ArchiveError::Limit("declared size overflow".into()))?;
        if total > limits.max_total_bytes {
            return Err(ArchiveError::Limit(format!(
                "declared uncompressed size exceeds {} bytes",
                limits.max_total_bytes
            )));
        }
        add_meta_path(&rel, false, &mut languages, &mut roots);
    }
    Ok(finish_info(
        archive_name,
        format,
        compressed_size,
        files,
        dirs,
        total,
        true,
        languages,
        roots,
        skipped,
        warnings,
    ))
}

fn stream_budget(limits: &ArchiveLimits, compressed_size: u64, format: ArchiveFormat) -> u64 {
    let allowed = limits.max_total_bytes.saturating_add(STREAM_ALLOWANCE);
    if format.is_tar() && matches!(format, ArchiveFormat::Tar) {
        return allowed;
    }
    let ratio_limit = compressed_size
        .saturating_mul(limits.max_ratio.max(1))
        .saturating_add(STREAM_ALLOWANCE);
    allowed.min(ratio_limit)
}

struct BudgetReader<R> {
    inner: R,
    remaining: u64,
    exceeded: Arc<AtomicBool>,
}

impl<R: Read> Read for BudgetReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if cancel::requested() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        if self.remaining == 0 {
            self.exceeded.store(true, Ordering::SeqCst);
            return Err(io::Error::other("decompressed stream exceeded its budget"));
        }
        let cap = buf.len().min(self.remaining as usize);
        let n = self.inner.read(&mut buf[..cap])?;
        self.remaining -= n as u64;
        if n == 0 && self.remaining == 0 {
            // Probe one more byte to distinguish a clean end at the exact limit
            // from an over-budget stream. The next read reports the limit.
        }
        Ok(n)
    }
}

fn map_zip_err(e: zip::result::ZipError) -> ArchiveError {
    match e {
        zip::result::ZipError::InvalidPassword => {
            ArchiveError::Encrypted("ZIP entry requires a password".into())
        }
        zip::result::ZipError::UnsupportedArchive(msg) => {
            if msg.contains("Password") || msg.contains("password") || msg.contains("encrypt") {
                ArchiveError::Encrypted(msg.to_string())
            } else {
                ArchiveError::Unsupported(msg.to_string())
            }
        }
        zip::result::ZipError::InvalidArchive(msg) => ArchiveError::Corrupted(msg.to_string()),
        zip::result::ZipError::CompressionMethodNotSupported(method) => {
            ArchiveError::Unsupported(format!("unsupported ZIP compression method {method}"))
        }
        zip::result::ZipError::FileNotFound => ArchiveError::Invalid("ZIP entry not found".into()),
        zip::result::ZipError::Io(e) => {
            if e.kind() == io::ErrorKind::Interrupted && cancel::requested() {
                ArchiveError::Cancelled
            } else {
                ArchiveError::Corrupted(e.to_string())
            }
        }
        _ => ArchiveError::Corrupted("unknown ZIP error".into()),
    }
}

fn map_7z_err(e: sevenz_rust2::Error) -> ArchiveError {
    use sevenz_rust2::Error as E;
    match e {
        E::PasswordRequired | E::MaybeBadPassword(_) => {
            ArchiveError::Encrypted("7z archive requires a password".into())
        }
        E::UnsupportedCompressionMethod(m) => {
            ArchiveError::Unsupported(format!("7z compression method {m}"))
        }
        E::UnsupportedVersion { major, minor } => {
            ArchiveError::Unsupported(format!("7z format version {major}.{minor}"))
        }
        E::ExternalUnsupported => ArchiveError::Unsupported("7z external header stream".into()),
        E::MaxMemLimited { max_kb, .. } => {
            ArchiveError::Limit(format!("7z decoder memory exceeds {max_kb} KiB"))
        }
        E::EntryLimitExceeded { max, .. } => {
            ArchiveError::Limit(format!("7z entry count exceeds {max}"))
        }
        E::TotalSizeLimitExceeded { max, .. } => {
            ArchiveError::Limit(format!("7z total size exceeds {max} bytes"))
        }
        E::BadSignature(_) => ArchiveError::Invalid("bad 7z signature".into()),
        E::ChecksumVerificationFailed | E::NextHeaderCrcMismatch => {
            ArchiveError::Corrupted("7z checksum verification failed".into())
        }
        E::Io(io, _) | E::FileOpen(io, _) => {
            if io.kind() == io::ErrorKind::Interrupted && cancel::requested() {
                ArchiveError::Cancelled
            } else {
                ArchiveError::Corrupted(io.to_string())
            }
        }
        other => ArchiveError::Corrupted(other.to_string()),
    }
}

fn map_tar_io(e: io::Error, exceeded: &Arc<AtomicBool>) -> ArchiveError {
    if e.kind() == io::ErrorKind::Interrupted && cancel::requested() {
        return ArchiveError::Cancelled;
    }
    if exceeded.load(Ordering::SeqCst) {
        return ArchiveError::Limit(
            "compressed stream exceeded the configured resource budget".into(),
        );
    }
    ArchiveError::Corrupted(e.to_string())
}

fn open_tar_reader(
    path: &Path,
    format: ArchiveFormat,
    limit: u64,
    exceeded: Arc<AtomicBool>,
) -> Result<Box<dyn Read>, ArchiveError> {
    let file = File::open(path).map_err(|e| io_err(path, e))?;
    let raw: Box<dyn Read> = match format {
        ArchiveFormat::Tar => Box::new(file),
        ArchiveFormat::TarGz => Box::new(flate2::read::MultiGzDecoder::new(file)),
        ArchiveFormat::TarBz2 => Box::new(bzip2::read::MultiBzDecoder::new(file)),
        ArchiveFormat::TarXz => Box::new(xz2::read::XzDecoder::new_multi_decoder(file)),
        ArchiveFormat::TarZst => match zstd::stream::read::Decoder::new(file) {
            Ok(dec) => Box::new(dec),
            Err(e) => return Err(ArchiveError::Corrupted(format!("invalid zstd stream: {e}"))),
        },
        _ => return Err(ArchiveError::Invalid("not a TAR format".into())),
    };
    Ok(Box::new(BudgetReader {
        inner: raw,
        remaining: limit,
        exceeded,
    }))
}

fn gzip_entry_name(archive_name: &str) -> String {
    let lower = archive_name.to_ascii_lowercase();
    if lower.ends_with(".gz") && archive_name.len() > 3 {
        archive_name[..archive_name.len() - 3].to_string()
    } else if lower.ends_with(".gzip") && archive_name.len() > 5 {
        archive_name[..archive_name.len() - 5].to_string()
    } else {
        "archive".to_string()
    }
}

fn reserved_windows_name(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or(segment)
        .trim()
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "CONIN$"
            | "CONOUT$"
            | "CLOCK$"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn validate_segment(segment: &str) -> Result<(), ArchiveError> {
    if segment.is_empty() || segment == "." || segment == ".." {
        return Err(ArchiveError::Unsafe(
            "empty, dot or parent path segment in archive entry".into(),
        ));
    }
    if segment.contains(':') {
        return Err(ArchiveError::Unsafe(format!(
            "drive or alternate-stream colon in archive entry `{segment}`"
        )));
    }
    if segment.ends_with('.') || segment.ends_with(' ') {
        return Err(ArchiveError::Unsafe(format!(
            "unsafe trailing dot or space in archive entry `{segment}`"
        )));
    }
    if reserved_windows_name(segment) {
        return Err(ArchiveError::Unsafe(format!(
            "Windows reserved device name in archive entry `{segment}`"
        )));
    }
    if segment.len() > 255 {
        return Err(ArchiveError::Limit(
            "archive path component is longer than 255 bytes".into(),
        ));
    }
    Ok(())
}

/// Normalize an untrusted entry name. Root/dot entries return `None`; paths
/// escaping the destination or using platform-unsafe forms are rejected.
pub fn normalize_archive_path(
    raw: &str,
    limits: &ArchiveLimits,
) -> Result<Option<String>, ArchiveError> {
    if raw.is_empty() || raw == "." || raw == "./" {
        return Ok(None);
    }
    if raw.contains('\0') || raw.chars().any(char::is_control) {
        return Err(ArchiveError::Unsafe(
            "archive entry contains control characters".into(),
        ));
    }
    let mut path = raw.replace('\\', "/");
    if path.starts_with('/') {
        return Err(ArchiveError::Unsafe(
            "absolute archive entry path is not allowed".into(),
        ));
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(ArchiveError::Unsafe(
            "drive-prefixed archive entry path is not allowed".into(),
        ));
    }
    while let Some(rest) = path.strip_prefix("./") {
        path = rest.to_string();
    }
    let mut parts = Vec::new();
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        validate_segment(segment)?;
        parts.push(segment);
    }
    if parts.is_empty() {
        return Ok(None);
    }
    let normalized = parts.join("/");
    if normalized.chars().count() > limits.max_path_chars || normalized.len() > 4096 {
        return Err(ArchiveError::Limit(format!(
            "archive entry path exceeds {} characters",
            limits.max_path_chars
        )));
    }
    Ok(Some(normalized))
}

fn claim_path(seen: &mut HashSet<String>, rel: &str) -> bool {
    let key = if cfg!(windows) {
        rel.to_ascii_lowercase()
    } else {
        rel.to_string()
    };
    seen.insert(key)
}

struct ExtractState<'a> {
    limits: &'a ArchiveLimits,
    archive_name: String,
    format: ArchiveFormat,
    compressed_size: u64,
    entries_seen: u64,
    files: u64,
    directories: u64,
    bytes_written: u64,
    skipped: Vec<ArchiveSkip>,
    warnings: Vec<String>,
    seen_paths: HashSet<String>,
    meta_paths: Vec<(String, bool)>,
    last_emit: Instant,
    error: Option<ArchiveError>,
}

impl<'a> ExtractState<'a> {
    fn new(
        limits: &'a ArchiveLimits,
        archive_name: String,
        format: ArchiveFormat,
        compressed_size: u64,
    ) -> Self {
        ExtractState {
            limits,
            archive_name,
            format,
            compressed_size,
            entries_seen: 0,
            files: 0,
            directories: 0,
            bytes_written: 0,
            skipped: Vec::new(),
            warnings: Vec::new(),
            seen_paths: HashSet::new(),
            meta_paths: Vec::new(),
            last_emit: Instant::now() - Duration::from_secs(1),
            error: None,
        }
    }

    fn check_cancel(&self) -> Result<(), ArchiveError> {
        if cancel::requested() {
            Err(ArchiveError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn reserve_entry(&mut self) -> Result<(), ArchiveError> {
        self.entries_seen += 1;
        if self.entries_seen as usize > self.limits.max_files {
            return Err(ArchiveError::Limit(format!(
                "archive contains more than {} entries",
                self.limits.max_files
            )));
        }
        Ok(())
    }

    fn skip(&mut self, path: &str, reason: &str) {
        self.skipped.push(ArchiveSkip {
            path: path.to_string(),
            reason: reason.to_string(),
        });
        if self.warnings.len() < 200 {
            self.warnings.push(format!("{reason}: {path}"));
        }
    }

    fn record_effective(&mut self, virtual_rel: &str, is_dir: bool) {
        self.meta_paths.push((virtual_rel.to_string(), is_dir));
    }

    fn check_total(&mut self, added: u64) -> Result<(), ArchiveError> {
        self.bytes_written = self
            .bytes_written
            .checked_add(added)
            .ok_or_else(|| ArchiveError::Limit("extracted size overflow".into()))?;
        if self.bytes_written > self.limits.max_total_bytes {
            return Err(ArchiveError::Limit(format!(
                "extracted data exceeds {} bytes",
                self.limits.max_total_bytes
            )));
        }
        if self.compressed_size > 0
            && self.bytes_written >= RATIO_MIN_SIZE
            && self.bytes_written
                > self
                    .compressed_size
                    .saturating_mul(self.limits.max_ratio.max(1))
        {
            return Err(ArchiveError::Limit(
                "archive expansion ratio exceeds the configured limit".into(),
            ));
        }
        Ok(())
    }

    fn maybe_emit(&mut self, rel: &str, force: bool) {
        let now = Instant::now();
        if force
            || self.entries_seen == 1
            || now.duration_since(self.last_emit) >= Duration::from_millis(75)
        {
            self.last_emit = now;
            progress::emit("reading", self.entries_seen, None, Some(rel));
        }
    }

    fn finish_info_with_prefix(&self, root_prefix: &str) -> ArchiveInfo {
        let mut languages = BTreeMap::new();
        let mut roots = BTreeSet::new();
        let mut files = 0u64;
        let mut dirs = 0u64;
        for (path, is_dir) in &self.meta_paths {
            let Some(rel) = path.strip_prefix(root_prefix) else {
                continue;
            };
            if rel.is_empty() {
                continue;
            }
            if *is_dir {
                dirs += 1;
            } else {
                files += 1;
            }
            add_meta_path(rel, *is_dir, &mut languages, &mut roots);
        }
        finish_info(
            self.archive_name.clone(),
            self.format,
            self.compressed_size,
            files,
            dirs,
            self.bytes_written,
            false,
            languages,
            roots,
            self.skipped.len() as u64,
            self.warnings.clone(),
        )
    }
}

/// Extract an archive into a private temporary workspace.
pub fn open_workspace(
    archive_path: &Path,
    limits: &ArchiveLimits,
) -> Result<ArchiveWorkspace, ArchiveError> {
    validate_limits(limits)?;
    if !archive_path.is_file() {
        return Err(ArchiveError::Invalid(
            "archive path does not exist or is not a regular file".into(),
        ));
    }
    let archive_name = archive_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "archive".to_string());
    let compressed_size = fs::metadata(archive_path)
        .map_err(|e| io_err(archive_path, e))?
        .len();
    let format = detect_format(archive_path, limits)?;
    if !format.extractable() {
        return Err(ArchiveError::Unsupported(
            "RAR archives are detected but extraction is not supported; convert to ZIP or extract manually"
                .into(),
        ));
    }
    progress::emit_message("validating", "archive signature and limits validated");
    let base = tempfile::Builder::new()
        .prefix("vibelint-archive-")
        .tempdir_in(temp_parent(limits)?)
        .map_err(|e| ArchiveError::Io(format!("could not create temporary workspace: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(base.path(), fs::Permissions::from_mode(0o700));
    }
    let extracted = extended_path(&base.path().join("extracted"));
    fs::create_dir_all(&extracted).map_err(|e| ArchiveError::Io(e.to_string()))?;
    let temp_root = base.path().to_path_buf();
    let mut state = ExtractState::new(limits, archive_name, format, compressed_size);
    progress::emit_message("reading", "extracting archive safely");
    extract_archive(archive_path, &extracted, "", 0, &mut state)?;
    if state.meta_paths.is_empty() {
        return Err(ArchiveError::Empty);
    }
    let root = choose_effective_root(&extracted)?;
    let root_prefix = root
        .strip_prefix(&extracted)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .filter(|s| !s.is_empty())
        .map(|s| format!("{s}/"))
        .unwrap_or_default();
    let info = state.finish_info_with_prefix(&root_prefix);
    progress::emit("reading", state.entries_seen, None, None);
    let mut skipped = state.skipped;
    // Report original project-relative paths even after a single archive root
    // directory is unwrapped for scanning.
    if !root_prefix.is_empty() {
        for entry in &mut skipped {
            if let Some(rest) = entry.path.strip_prefix(&root_prefix) {
                entry.path = rest.to_string();
            }
        }
    }
    let mut info = info;
    if !root_prefix.is_empty() {
        for warning in &mut info.warnings {
            if let Some((_, rest)) = warning.split_once(&root_prefix) {
                // Keep the human-readable prefix (for example "link entry
                // skipped: ") and remove only the redundant archive root.
                let head_len = warning.len() - rest.len() - root_prefix.len();
                warning.replace_range(head_len..head_len + root_prefix.len(), "");
            }
        }
    }
    Ok(ArchiveWorkspace {
        base,
        extracted_root: root,
        temp_root,
        info,
        skipped,
        archive_path: archive_path.to_path_buf(),
    })
}

fn choose_effective_root(extracted: &Path) -> Result<PathBuf, ArchiveError> {
    let mut entries = Vec::new();
    let rd = fs::read_dir(extracted).map_err(|e| ArchiveError::Io(e.to_string()))?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "__MACOSX" || name == ".DS_Store" {
            continue;
        }
        entries.push((
            name,
            entry.path(),
            entry.file_type().map(|t| t.is_dir()).unwrap_or(false),
        ));
    }
    if entries.len() == 1 && entries[0].2 {
        return Ok(entries[0].1.clone());
    }
    if entries.is_empty() {
        return Err(ArchiveError::Empty);
    }
    Ok(extracted.to_path_buf())
}

fn extract_archive(
    path: &Path,
    dest_root: &Path,
    virtual_prefix: &str,
    depth: u32,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    state.check_cancel()?;
    let actual_format = detect_format(path, state.limits)?;
    match actual_format {
        ArchiveFormat::Zip => extract_zip(path, dest_root, virtual_prefix, depth, state),
        ArchiveFormat::SevenZ => extract_7z(path, dest_root, virtual_prefix, depth, state),
        ArchiveFormat::Gzip => extract_gzip(path, dest_root, virtual_prefix, depth, state),
        ArchiveFormat::Rar => Err(ArchiveError::Unsupported(
            "RAR archives are detected but extraction is not supported".into(),
        )),
        _ => extract_tar(path, actual_format, dest_root, virtual_prefix, depth, state),
    }
}

fn fs_join_extended(root: &Path, rel: &str) -> PathBuf {
    let mut out = root.to_path_buf();
    for part in rel.split('/') {
        out.push(part);
    }
    out
}

fn ensure_parent(path: &Path) -> Result<(), ArchiveError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| ArchiveError::Io(e.to_string()))?;
    }
    Ok(())
}

fn create_directory(
    dest_root: &Path,
    rel: &str,
    virtual_prefix: &str,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let dest = fs_join_extended(dest_root, rel);
    match fs::symlink_metadata(&dest) {
        Ok(meta) if meta.file_type().is_file() => {
            state.skip(
                &format!("{virtual_prefix}{rel}"),
                "directory conflicts with an existing file",
            );
            return Ok(());
        }
        _ => {}
    }
    fs::create_dir_all(&dest).map_err(|e| ArchiveError::Io(e.to_string()))?;
    state.record_effective(&format!("{virtual_prefix}{rel}"), true);
    Ok(())
}

fn create_regular_file(
    dest_root: &Path,
    rel: &str,
    virtual_prefix: &str,
    state: &mut ExtractState<'_>,
) -> Result<Option<File>, ArchiveError> {
    let dest = fs_join_extended(dest_root, rel);
    if dest.is_dir() {
        state.skip(
            &format!("{virtual_prefix}{rel}"),
            "file entry conflicts with an existing directory",
        );
        return Ok(None);
    }
    ensure_parent(&dest)?;
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => {
                ArchiveError::Unsafe(format!("path collision while extracting `{rel}`"))
            }
            io::ErrorKind::PermissionDenied => {
                ArchiveError::Io(format!("permission denied while extracting `{rel}`"))
            }
            _ => ArchiveError::Io(format!("could not create `{rel}`: {e}")),
        })?;
    state.record_effective(&format!("{virtual_prefix}{rel}"), false);
    Ok(Some(file))
}

fn map_stream_read(e: io::Error, rel: &str) -> ArchiveError {
    if e.kind() == io::ErrorKind::Interrupted && cancel::requested() {
        ArchiveError::Cancelled
    } else {
        ArchiveError::Corrupted(format!("could not read entry `{rel}`: {e}"))
    }
}

#[allow(clippy::too_many_arguments)]
fn extract_entry_stream<R: Read + ?Sized>(
    reader: &mut R,
    raw_name: &str,
    dest_root: &Path,
    virtual_prefix: &str,
    depth: u32,
    expected: Option<u64>,
    compressed: Option<u64>,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let rel = match normalize_archive_path(raw_name, state.limits)? {
        Some(rel) => rel,
        None => return Ok(()),
    };
    let virtual_rel = format!("{virtual_prefix}{rel}");
    if !claim_path(&mut state.seen_paths, &virtual_rel) {
        state.skip(&virtual_rel, "duplicate archive entry skipped");
        return Ok(());
    }
    state.reserve_entry()?;
    if let Some(expected) = expected {
        if expected > state.limits.max_file_bytes {
            return Err(ArchiveError::Limit(format!(
                "entry `{virtual_rel}` declares more than {} bytes",
                state.limits.max_file_bytes
            )));
        }
        if let Some(comp) = compressed {
            if expected >= RATIO_MIN_SIZE
                && comp > 0
                && expected > comp.saturating_mul(state.limits.max_ratio.max(1))
            {
                return Err(ArchiveError::Limit(format!(
                    "entry `{virtual_rel}` exceeds the configured compression ratio"
                )));
            }
        }
    }
    state.maybe_emit(&virtual_rel, false);

    let mut head = [0u8; 16];
    let mut head_len = 0usize;
    let mut total = 0u64;
    while head_len < 16 {
        let n = reader
            .read(&mut head[head_len..])
            .map_err(|e| map_stream_read(e, &virtual_rel))?;
        if n == 0 {
            break;
        }
        head_len += n;
        total += n as u64;
        if let Some(expected) = expected {
            if total > expected {
                return Err(ArchiveError::Corrupted(format!(
                    "entry `{virtual_rel}` is larger than its declared size"
                )));
            }
        }
        if total > state.limits.max_file_bytes {
            return Err(ArchiveError::Limit(format!(
                "entry `{virtual_rel}` exceeds the {} byte file limit",
                state.limits.max_file_bytes
            )));
        }
    }
    let nested_format = if head_len >= 4 {
        detect_format_from_bytes(&head[..head_len])
    } else {
        None
    };
    let is_nested = nested_format.is_some();
    let nested_allowed = is_nested && depth < state.limits.max_depth;
    let file = create_regular_file(dest_root, &rel, virtual_prefix, state)?;
    let mut out = match file {
        Some(f) => BufWriter::new(f),
        None => return Ok(()),
    };
    state.check_total(total)?;
    out.write_all(&head[..head_len])
        .map_err(|e| ArchiveError::Io(e.to_string()))?;
    let mut buf = [0u8; CHUNK];
    loop {
        state.check_cancel()?;
        let n = reader
            .read(&mut buf)
            .map_err(|e| map_stream_read(e, &virtual_rel))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if let Some(expected) = expected {
            if total > expected {
                return Err(ArchiveError::Corrupted(format!(
                    "entry `{virtual_rel}` is larger than its declared size"
                )));
            }
        }
        if total > state.limits.max_file_bytes {
            return Err(ArchiveError::Limit(format!(
                "entry `{virtual_rel}` exceeds the {} byte file limit",
                state.limits.max_file_bytes
            )));
        }
        state.check_total(n as u64)?;
        out.write_all(&buf[..n])
            .map_err(|e| ArchiveError::Io(e.to_string()))?;
    }
    if let Some(expected) = expected {
        if total != expected {
            return Err(ArchiveError::Corrupted(format!(
                "entry `{virtual_rel}` is smaller than its declared size"
            )));
        }
    }
    out.flush().map_err(|e| ArchiveError::Io(e.to_string()))?;
    drop(out);
    state.files += 1;
    if is_nested {
        if nested_allowed {
            let nested_dir_rel = format!("{rel}.extracted");
            let nested_dest = fs_join_extended(dest_root, &nested_dir_rel);
            fs::create_dir_all(&nested_dest).map_err(|e| ArchiveError::Io(e.to_string()))?;
            let nested_prefix = format!("{virtual_prefix}{nested_dir_rel}/");
            let nested_path = fs_join_extended(dest_root, &rel);
            state.warnings.push(format!(
                "nested archive `{virtual_rel}` extracted (depth {})",
                depth + 1
            ));
            if let Err(e) =
                extract_archive(&nested_path, &nested_dest, &nested_prefix, depth + 1, state)
            {
                state.skip(
                    &nested_prefix,
                    &format!("nested archive extraction failed: {}", e.code()),
                );
            }
        } else {
            state.warnings.push(format!(
                "nested archive `{virtual_rel}` detected; recursion depth limit reached"
            ));
        }
    }
    Ok(())
}

fn detect_format_from_bytes(bytes: &[u8]) -> Option<ArchiveFormat> {
    if bytes.starts_with(b"PK\x03\x04") {
        Some(ArchiveFormat::Zip)
    } else if bytes.starts_with(b"7z\xbc\xaf'\x1c") {
        Some(ArchiveFormat::SevenZ)
    } else if bytes.starts_with(&[0x1f, 0x8b]) {
        Some(ArchiveFormat::TarGz)
    } else if bytes.starts_with(b"BZh") {
        Some(ArchiveFormat::TarBz2)
    } else if bytes.starts_with(&[0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00]) {
        Some(ArchiveFormat::TarXz)
    } else if bytes.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        Some(ArchiveFormat::TarZst)
    } else if bytes.starts_with(b"Rar!\x1a\x07") {
        Some(ArchiveFormat::Rar)
    } else {
        None
    }
}

fn extract_zip(
    path: &Path,
    dest_root: &Path,
    virtual_prefix: &str,
    depth: u32,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let OpenedZip {
        mut archive,
        _temp,
        duplicates,
        total_entries,
    } = open_zip(path, state.limits)?;
    if total_entries > state.limits.max_files {
        return Err(ArchiveError::Limit(format!(
            "archive declares {total_entries} entries, above the limit of {}",
            state.limits.max_files
        )));
    }
    for name in &duplicates {
        if let Some(rel) = normalize_archive_path(name, state.limits)? {
            let vr = format!("{virtual_prefix}{rel}");
            state.reserve_entry()?;
            state.skip(
                &vr,
                "duplicate archive entry skipped (first occurrence kept)",
            );
        }
    }
    for i in 0..archive.len() {
        state.check_cancel()?;
        let mut entry = archive.by_index(i).map_err(map_zip_err)?;
        if entry.encrypted() {
            return Err(ArchiveError::Encrypted(
                "ZIP entries are encrypted; passwords are not supported".into(),
            ));
        }
        let raw = entry.name().map_err(map_zip_err)?.into_owned();
        if entry.is_dir() {
            let rel = match normalize_archive_path(&raw, state.limits)? {
                Some(rel) => rel,
                None => continue,
            };
            let vr = format!("{virtual_prefix}{rel}");
            if !claim_path(&mut state.seen_paths, &vr) {
                state.skip(&vr, "duplicate archive entry skipped");
                continue;
            }
            state.reserve_entry()?;
            state.directories += 1;
            create_directory(dest_root, &rel, virtual_prefix, state)?;
            state.maybe_emit(&vr, false);
            continue;
        }
        if !zip_entry_regular(&entry) {
            let rel = normalize_archive_path(&raw, state.limits)?.unwrap_or_else(|| raw.clone());
            state.reserve_entry()?;
            state.skip(
                &format!("{virtual_prefix}{rel}"),
                if entry.is_symlink() {
                    "symbolic link entry skipped"
                } else {
                    "special file entry skipped"
                },
            );
            continue;
        }
        let expected = Some(entry.size());
        let compressed = Some(entry.compressed_size());
        extract_entry_stream(
            &mut entry,
            &raw,
            dest_root,
            virtual_prefix,
            depth,
            expected,
            compressed,
            state,
        )?;
    }
    Ok(())
}

fn extract_tar(
    path: &Path,
    format: ArchiveFormat,
    dest_root: &Path,
    virtual_prefix: &str,
    depth: u32,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let stream_limit = stream_budget(state.limits, state.compressed_size, format);
    let exceeded = Arc::new(AtomicBool::new(false));
    let reader = open_tar_reader(path, format, stream_limit, exceeded.clone())?;
    let mut tar = tar::Archive::new(reader);
    let entries = tar.entries().map_err(|e| map_tar_io(e, &exceeded))?;
    for entry in entries {
        state.check_cancel()?;
        let mut entry = entry.map_err(|e| map_tar_io(e, &exceeded))?;
        let raw = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            let rel = match normalize_archive_path(&raw, state.limits)? {
                Some(rel) => rel,
                None => continue,
            };
            let vr = format!("{virtual_prefix}{rel}");
            if !claim_path(&mut state.seen_paths, &vr) {
                state.skip(&vr, "duplicate archive entry skipped");
                continue;
            }
            state.reserve_entry()?;
            state.directories += 1;
            create_directory(dest_root, &rel, virtual_prefix, state)?;
            state.maybe_emit(&vr, false);
            continue;
        }
        if !kind.is_file() {
            let rel = normalize_archive_path(&raw, state.limits)?.unwrap_or_else(|| raw.clone());
            state.reserve_entry()?;
            let reason = if kind.is_symlink() || kind.is_hard_link() {
                "link entry skipped"
            } else if kind.is_fifo() || kind.is_character_special() || kind.is_block_special() {
                "special file entry skipped"
            } else {
                "non-regular TAR entry skipped"
            };
            state.skip(&format!("{virtual_prefix}{rel}"), reason);
            continue;
        }
        let expected = Some(
            entry
                .header()
                .size()
                .map_err(|e| ArchiveError::Corrupted(format!("invalid TAR size: {e}")))?,
        );
        let res = extract_entry_stream(
            &mut entry,
            &raw,
            dest_root,
            virtual_prefix,
            depth,
            expected,
            None,
            state,
        );
        if let Err(e) = res {
            if exceeded.load(Ordering::SeqCst) {
                return Err(ArchiveError::Limit(
                    "compressed stream exceeded the configured budget".into(),
                ));
            }
            return Err(e);
        }
    }
    Ok(())
}

fn extract_7z(
    path: &Path,
    dest_root: &Path,
    virtual_prefix: &str,
    depth: u32,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let file = File::open(path).map_err(|e| io_err(path, e))?;
    let mem_kb = (state.limits.max_memory_bytes / 1024).clamp(4096, 1024 * 1024) as usize;
    let mut reader = sevenz_rust2::ArchiveReader::new_with_memory_limit(
        file,
        sevenz_rust2::Password::empty(),
        mem_kb,
    )
    .map_err(map_7z_err)?;
    let archive = reader.archive();
    if archive.files.len() > state.limits.max_files {
        return Err(ArchiveError::Limit(format!(
            "archive declares {} entries, above the limit of {}",
            archive.files.len(),
            state.limits.max_files
        )));
    }
    for i in 0..archive.files.len() {
        if archive.is_file_encrypted(i) {
            return Err(ArchiveError::Encrypted(
                "7z entries are encrypted; passwords are not supported".into(),
            ));
        }
    }
    reader.set_thread_count(1);
    let limits = state.limits;
    let result = reader.for_each_entries(|entry, data| {
        if cancel::requested() {
            return Err(sevenz_rust2::Error::Io(
                io::Error::new(io::ErrorKind::Interrupted, "cancelled"),
                "".into(),
            ));
        }
        let res = (|| -> Result<(), ArchiveError> {
            let raw = entry.name();
            if entry.is_directory() {
                let rel = match normalize_archive_path(raw, limits)? {
                    Some(rel) => rel,
                    None => return Ok(()),
                };
                let vr = format!("{virtual_prefix}{rel}");
                if !claim_path(&mut state.seen_paths, &vr) {
                    state.skip(&vr, "duplicate archive entry skipped");
                    return Ok(());
                }
                state.reserve_entry()?;
                state.directories += 1;
                create_directory(dest_root, &rel, virtual_prefix, state)?;
                state.maybe_emit(&vr, false);
                return Ok(());
            }
            if entry.is_anti_item() {
                return Ok(());
            }
            extract_entry_stream(
                data,
                raw,
                dest_root,
                virtual_prefix,
                depth,
                Some(entry.size()),
                None,
                state,
            )
        })();
        if let Err(e) = res {
            state.error = Some(e);
            Err(sevenz_rust2::Error::Io(
                io::Error::other("vibelint extraction stopped"),
                "".into(),
            ))
        } else {
            Ok(true)
        }
    });
    if let Some(e) = state.error.take() {
        return Err(e);
    }
    result.map_err(map_7z_err)?;
    Ok(())
}

fn extract_gzip(
    path: &Path,
    dest_root: &Path,
    virtual_prefix: &str,
    depth: u32,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let file = File::open(path).map_err(|e| io_err(path, e))?;
    let stream_limit = stream_budget(state.limits, state.compressed_size, ArchiveFormat::Gzip);
    let exceeded = Arc::new(AtomicBool::new(false));
    let mut decoder = BudgetReader {
        inner: flate2::read::MultiGzDecoder::new(file),
        remaining: stream_limit,
        exceeded: exceeded.clone(),
    };
    let name = gzip_entry_name(&state.archive_name);
    let expected = None;
    let res = extract_entry_stream(
        &mut decoder,
        &name,
        dest_root,
        virtual_prefix,
        depth,
        expected,
        None,
        state,
    );
    if let Err(e) = res {
        if exceeded.load(Ordering::SeqCst) {
            return Err(ArchiveError::Limit(
                "gzip stream exceeded the configured resource budget".into(),
            ));
        }
        return Err(e);
    }
    Ok(())
}
