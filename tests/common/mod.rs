//! Shared helpers for integration tests. Tests invoke the compiled binary and
//! construct fixtures in temporary directories.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_vibelint")
}

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

pub fn demo_fixture() -> PathBuf {
    fixtures().join("demo")
}

pub fn rust_acceptance_fixture() -> PathBuf {
    fixtures().join("rust-acceptance")
}

/// Create a unique temporary directory (removed on drop).
pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(tag: &str) -> TempDir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "vibelint-test-{}-{}-{}-{}",
            tag,
            std::process::id(),
            n,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        TempDir { path }
    }

    pub fn join(&self, rel: &str) -> PathBuf {
        self.path.join(rel)
    }

    /// Write a file (creating parent directories), always with LF line endings.
    pub fn write(&self, rel: &str, content: &str) {
        let p = self.path.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(&p, content.as_bytes()).expect("write fixture file");
    }

    pub fn write_bytes(&self, rel: &str, content: &[u8]) {
        let p = self.path.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(&p, content).expect("write fixture bytes");
    }

    pub fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.path.join(rel)).expect("read fixture file")
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.path.join(rel).exists()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Copy a fixture directory tree recursively (no symlinks followed).
pub fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create dir");
    for entry in fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("dir entry");
        let ft = entry.file_type().expect("file type");
        let dst = to.join(entry.file_name());
        if ft.is_dir() {
            copy_dir(&entry.path(), &dst);
        } else if ft.is_file() {
            fs::copy(entry.path(), &dst).expect("copy file");
        }
    }
}

pub fn run(args: &[&str]) -> Output {
    run_in(Path::new(env!("CARGO_MANIFEST_DIR")), args, &[])
}

pub fn run_in(cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(bin());
    cmd.args(args).current_dir(cwd).stdin(Stdio::null());
    // Keep the test environment deterministic.
    cmd.env_remove("NO_COLOR");
    cmd.env_remove("NO_PROGRESS");
    cmd.env_remove("CLICOLOR_FORCE");
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.output().expect("run vibelint")
}

pub fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

pub fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

pub fn code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}

/// Parse JSON output and assert the exit code.
pub fn json(o: &Output) -> serde_json::Value {
    let s = stdout(o);
    serde_json::from_str(&s).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON: {e}\nstdout:\n{s}\nstderr:\n{}",
            stderr(o)
        )
    })
}

pub fn pretty(v: &serde_json::Value) -> String {
    serde_json::to_string_pretty(v).unwrap()
}

pub fn findings(v: &serde_json::Value) -> Vec<serde_json::Value> {
    v["findings"].as_array().cloned().unwrap_or_default()
}

/// (rule_id, status, path, line) tuples for quick assertions.
pub fn brief(v: &serde_json::Value) -> Vec<(String, String, String, u64)> {
    findings(v)
        .iter()
        .map(|f| {
            (
                f["rule_id"].as_str().unwrap_or("").to_string(),
                f["status"].as_str().unwrap_or("").to_string(),
                f["location"]["path"].as_str().unwrap_or("").to_string(),
                f["location"]["line"].as_u64().unwrap_or(0),
            )
        })
        .collect()
}

pub fn has_rule_at(
    v: &serde_json::Value,
    rule: &str,
    path: &str,
    line: u64,
    status: Option<&str>,
) -> bool {
    brief(v).iter().any(|(r, s, p, l)| {
        r == rule && p == path && *l == line && status.map(|st| st == s).unwrap_or(true)
    })
}

pub fn rule_count(v: &serde_json::Value, rule: &str) -> usize {
    findings(v).iter().filter(|f| f["rule_id"] == rule).count()
}

pub fn assert_no_ansi(s: &str) {
    assert!(
        !s.contains('\u{1b}'),
        "output contains ANSI escape sequences: {s:?}"
    );
}

/// Find `git` on PATH and run it in `dir`, panicking on failure.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "VibeLint Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "VibeLint Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|e| panic!("git {args:?} failed to start: {e}"));
    assert!(
        out.status.success(),
        "git {args:?} failed: {}\n{}",
        stderr(&out),
        stdout(&out)
    );
    stdout(&out)
}

pub fn git_available() -> bool {
    Command::new("git")
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Initialize a Git repository in `dir` with a deterministic local identity and
/// no line-ending conversion (so content hashes are stable everywhere).
pub fn git_init(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.name", "VibeLint Test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "core.autocrlf", "false"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

pub fn git_commit_all(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", msg]);
}

/// Snapshot of every file under `dir` (relative path → bytes), excluding .git.
pub fn snapshot_files(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, cur: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        let Ok(rd) = fs::read_dir(cur) else { return };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name == ".git" {
                continue;
            }
            let p = e.path();
            let Ok(ft) = fs::symlink_metadata(&p).map(|m| m.file_type()) else {
                continue;
            };
            if ft.is_symlink() {
                out.insert(
                    p.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    b"<symlink>".to_vec(),
                );
            } else if ft.is_dir() {
                walk(base, &p, out);
            } else if ft.is_file() {
                out.insert(
                    p.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    fs::read(&p).unwrap_or_default(),
                );
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// Git state visible from `git status --porcelain` plus HEAD and index listing.
pub fn git_state(dir: &Path) -> String {
    let status = git(dir, &["status", "--porcelain=v1", "--untracked-files=all"]);
    let head = git(dir, &["rev-parse", "HEAD"]);
    let ls = git(dir, &["ls-files", "--stage"]);
    format!("HEAD:{head}\nSTATUS:{status}\nINDEX:{ls}")
}

/// Standard package.json with no runtime dependencies.
pub fn write_pkg(t: &TempDir, name: &str) {
    t.write(
        "package.json",
        &format!("{{ \"name\": \"{name}\", \"private\": true, \"dependencies\": {{}} }}\n"),
    );
}
