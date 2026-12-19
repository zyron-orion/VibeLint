//! Behavioral tests for install.sh and install.ps1 against a local fake release
//! mirror (file:// URLs). No network access is used.

mod common;

use common::*;
use std::path::{Path, PathBuf};
use std::process::Command;

fn file_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    if s.starts_with('/') {
        format!("file://{s}")
    } else {
        format!("file:///{s}")
    }
}

fn find_bash() -> PathBuf {
    if cfg!(windows) {
        for candidate in [
            r"C:\Program Files\Git\bin\bash.exe",
            r"C:\Program Files\Git\usr\bin\bash.exe",
            r"C:\Program Files (x86)\Git\bin\bash.exe",
        ] {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return p;
            }
        }
        panic!("Git Bash (bash.exe) is required to test install.sh on Windows");
    }
    PathBuf::from("bash")
}

#[cfg(windows)]
fn find_powershell() -> &'static str {
    for candidate in ["pwsh", "powershell", "powershell.exe"] {
        let ok = Command::new(candidate)
            .args(["-NoProfile", "-Command", "exit 0"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            return candidate;
        }
    }
    panic!("PowerShell (pwsh or powershell) is required to test install.ps1");
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v[7] = v[6];
            v[6] = v[5];
            v[5] = v[4];
            v[4] = v[3].wrapping_add(t1);
            v[3] = v[2];
            v[2] = v[1];
            v[1] = v[0];
            v[0] = t1.wrapping_add(t2);
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// Create a fake release mirror directory with the given assets.
fn fake_release(dir: &Path, assets: &[(&str, &[u8])]) -> Vec<(String, String)> {
    std::fs::create_dir_all(dir).unwrap();
    let mut sums = Vec::new();
    for (name, bytes) in assets {
        std::fs::write(dir.join(name), bytes).unwrap();
        sums.push((name.to_string(), sha256_hex(bytes)));
    }
    let text: String = sums.iter().map(|(n, h)| format!("{h}  {n}\n")).collect();
    std::fs::write(dir.join("SHA256SUMS"), text).unwrap();
    sums
}

fn write_sums(dir: &Path, entries: &[(String, String)]) {
    let text: String = entries.iter().map(|(n, h)| format!("{h}  {n}\n")).collect();
    std::fs::write(dir.join("SHA256SUMS"), text).unwrap();
}

fn sh_asset(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho \"vibelint {version}\"\n").into_bytes()
}

fn run_install_sh(
    release: &Path,
    os: &str,
    arch: &str,
    dir: &Path,
    extra_args: &[&str],
    tmpdir: &Path,
) -> std::process::Output {
    let bash = find_bash();
    let script = repo_root().join("install.sh");
    let script_arg = script.to_string_lossy().replace('\\', "/");
    let mut cmd = Command::new(&bash);
    cmd.arg(script_arg)
        .args(extra_args)
        .env("VIBELINT_RELEASE_BASE_URL", file_url(release))
        .env("VIBELINT_OS", os)
        .env("VIBELINT_ARCH", arch)
        .env("VIBELINT_INSTALL_DIR", dir)
        .env("TMPDIR", tmpdir.to_string_lossy().replace('\\', "/"))
        .env_remove("VIBELINT_LIBC")
        .env_remove("VIBELINT_VERSION");
    cmd.output().expect("run install.sh")
}

fn combined(o: &std::process::Output) -> String {
    format!("{}{}", stdout(o), stderr(o))
}

#[test]
fn sha256_helper_matches_known_vectors() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn install_sh_selects_the_right_asset_for_each_supported_platform() {
    let t = TempDir::new("inst-sh-platforms");
    let rel = t.join("rel");
    let v = "9.9.9-test";
    let assets: Vec<(&str, Vec<u8>)> = [
        "vibelint-Linux-X64",
        "vibelint-Linux-X64-MUSL",
        "vibelint-Linux-ARM64-MUSL",
        "vibelint-macOS-ARM64",
        "vibelint-macOS-X64",
    ]
    .iter()
    .map(|name| (*name, sh_asset(&format!("{v}-{name}"))))
    .collect();
    let refs: Vec<(&str, &[u8])> = assets.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    fake_release(&rel, &refs);
    let cases = [
        ("Linux", "x86_64", "vibelint-Linux-X64"),
        ("Linux", "aarch64", "vibelint-Linux-ARM64-MUSL"),
        ("Darwin", "arm64", "vibelint-macOS-ARM64"),
        ("Darwin", "x86_64", "vibelint-macOS-X64"),
    ];
    for (i, (os, arch, expected)) in cases.iter().enumerate() {
        let dir = t.join(&format!("install dir {i}"));
        let tmp = t.join(&format!("tmp {i}"));
        std::fs::create_dir_all(&tmp).unwrap();
        let o = run_install_sh(&rel, os, arch, &dir, &[], &tmp);
        assert!(o.status.success(), "{os}/{arch} failed:\n{}", combined(&o));
        let installed = dir.join("vibelint");
        assert!(installed.is_file(), "{os}/{arch}: binary missing");
        let out = Command::new(find_bash())
            .arg(installed.to_string_lossy().replace('\\', "/"))
            .arg("--version")
            .output()
            .unwrap();
        assert_eq!(stdout(&out).trim(), format!("vibelint {v}-{expected}"));
        assert!(
            combined(&o).contains("Checksum verified"),
            "installer must verify checksums: {}",
            combined(&o)
        );
        assert!(
            combined(&o).contains("is not on your PATH"),
            "installer must print PATH guidance without editing shell files"
        );
        // Temporary directory is cleaned up.
        let leftovers: Vec<_> = std::fs::read_dir(&tmp).unwrap().flatten().collect();
        assert!(
            leftovers.is_empty(),
            "temp files left behind: {leftovers:?}"
        );
    }
}

#[test]
fn install_sh_prefers_musl_when_requested_or_on_alpine() {
    let t = TempDir::new("inst-sh-musl");
    let rel = t.join("rel");
    fake_release(
        &rel,
        &[
            ("vibelint-Linux-X64", &sh_asset("glibc-build")),
            ("vibelint-Linux-X64-MUSL", &sh_asset("musl-build")),
        ],
    );
    let dir = t.join("bin");
    let tmp = t.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let mut cmd = Command::new(find_bash());
    cmd.arg(
        repo_root()
            .join("install.sh")
            .to_string_lossy()
            .replace('\\', "/"),
    )
    .env("VIBELINT_RELEASE_BASE_URL", file_url(&rel))
    .env("VIBELINT_OS", "Linux")
    .env("VIBELINT_ARCH", "x86_64")
    .env("VIBELINT_LIBC", "musl")
    .env("VIBELINT_INSTALL_DIR", &dir)
    .env("TMPDIR", tmp.to_string_lossy().replace('\\', "/"));
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "{}", combined(&o));
    let out = Command::new(find_bash())
        .arg(dir.join("vibelint").to_string_lossy().replace('\\', "/"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(stdout(&out).trim(), "vibelint musl-build");
}

#[test]
fn install_sh_rejects_invalid_checksums_and_keeps_existing_installation() {
    let t = TempDir::new("inst-sh-checksum");
    let rel = t.join("rel");
    fake_release(&rel, &[("vibelint-Linux-X64", &sh_asset("v2"))]);
    let dir = t.join("bin with space");
    std::fs::create_dir_all(&dir).unwrap();
    let existing = dir.join("vibelint");
    std::fs::write(&existing, b"old-working-binary").unwrap();
    // Tamper with the binary after SHA256SUMS was generated.
    let mut bytes = std::fs::read(rel.join("vibelint-Linux-X64")).unwrap();
    bytes.extend_from_slice(b"/* tampered */\n");
    std::fs::write(rel.join("vibelint-Linux-X64"), bytes).unwrap();

    let tmp = t.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let o = run_install_sh(&rel, "Linux", "x86_64", &dir, &[], &tmp);
    assert!(!o.status.success(), "tampered download must fail");
    let msg = combined(&o);
    assert!(msg.contains("checksum mismatch"), "{msg}");
    assert_eq!(std::fs::read(&existing).unwrap(), b"old-working-binary");
    assert!(std::fs::read_dir(&tmp).unwrap().flatten().next().is_none());
}

#[test]
fn install_sh_fails_safely_on_missing_asset_or_missing_checksum() {
    let t = TempDir::new("inst-sh-missing");
    let rel = t.join("rel");
    // SHA256SUMS lists only Linux ARM64; macOS x64 is missing.
    fake_release(&rel, &[("vibelint-Linux-ARM64-MUSL", &sh_asset("arm"))]);
    let dir = t.join("bin");
    let tmp = t.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let o = run_install_sh(&rel, "Darwin", "x86_64", &dir, &[], &tmp);
    assert!(!o.status.success());
    assert!(
        combined(&o).contains("no official binary"),
        "{}",
        combined(&o)
    );
    assert!(!dir.join("vibelint").exists());

    // Listed in SHA256SUMS but the asset file itself is missing.
    let sums = std::fs::read_to_string(rel.join("SHA256SUMS")).unwrap();
    let line = sums
        .lines()
        .next()
        .unwrap()
        .replace("Linux-ARM64-MUSL", "Linux-X64");
    write_sums(
        &rel,
        &[(
            line.split_whitespace().nth(1).unwrap().to_string(),
            line.split_whitespace().next().unwrap().to_string(),
        )],
    );
    let o = run_install_sh(&rel, "Linux", "x86_64", &dir, &[], &tmp);
    assert!(!o.status.success());
    assert!(
        combined(&o).contains("could not download"),
        "{}",
        combined(&o)
    );
    assert!(!dir.join("vibelint").exists());

    // Completely unreachable release base (network failure equivalent).
    let missing = t.join("does-not-exist");
    let o = run_install_sh(&missing, "Linux", "x86_64", &dir, &[], &tmp);
    assert!(!o.status.success());
    assert!(
        combined(&o).contains("could not download SHA256SUMS"),
        "{}",
        combined(&o)
    );
    assert!(!dir.join("vibelint").exists());
}

#[test]
fn install_sh_reports_unsupported_platforms_and_help() {
    let t = TempDir::new("inst-sh-unsupported");
    let rel = t.join("rel");
    fake_release(&rel, &[("vibelint-Linux-X64", &sh_asset("x"))]);
    let dir = t.join("bin");
    let tmp = t.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let o = run_install_sh(&rel, "Plan9", "x86_64", &dir, &[], &tmp);
    assert!(!o.status.success());
    assert!(
        combined(&o).contains("unsupported operating system"),
        "{}",
        combined(&o)
    );
    let o = run_install_sh(&rel, "Linux", "riscv64", &dir, &[], &tmp);
    assert!(!o.status.success());
    assert!(
        combined(&o).contains("unsupported CPU architecture"),
        "{}",
        combined(&o)
    );
    let o = run_install_sh(&rel, "MINGW64_NT-10.0", "x86_64", &dir, &[], &tmp);
    assert!(!o.status.success());
    assert!(combined(&o).contains("install.ps1"), "{}", combined(&o));
    let o = run_install_sh(&rel, "Linux", "x86_64", &dir, &["--help"], &tmp);
    assert!(o.status.success());
    let h = combined(&o);
    assert!(h.contains("--version") && h.contains("--dir") && h.contains("Uninstall"));
    assert!(
        h.contains("inspect"),
        "help should mention the download-inspect-run alternative"
    );
}

#[test]
fn install_sh_supports_reinstall_and_keeps_previous_on_failed_upgrade() {
    let t = TempDir::new("inst-sh-upgrade");
    let rel = t.join("rel");
    let dir = t.join("my bin");
    let tmp = t.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    fake_release(&rel, &[("vibelint-Linux-X64", &sh_asset("1.0.0"))]);
    let o = run_install_sh(
        &rel,
        "Linux",
        "x86_64",
        &dir,
        &["--version", "v0.3.0"],
        &tmp,
    );
    assert!(o.status.success(), "{}", combined(&o));
    let version = |p: &Path| {
        let out = Command::new(find_bash())
            .arg(p.to_string_lossy().replace('\\', "/"))
            .arg("--version")
            .output()
            .unwrap();
        stdout(&out).trim().to_string()
    };
    assert_eq!(version(&dir.join("vibelint")), "vibelint 1.0.0");

    // Successful upgrade.
    fake_release(&rel, &[("vibelint-Linux-X64", &sh_asset("2.0.0"))]);
    let o = run_install_sh(&rel, "Linux", "x86_64", &dir, &[], &tmp);
    assert!(o.status.success(), "{}", combined(&o));
    assert_eq!(version(&dir.join("vibelint")), "vibelint 2.0.0");

    // Failed upgrade (checksum mismatch) keeps 2.0.0.
    std::fs::write(rel.join("vibelint-Linux-X64"), sh_asset("3.0.0-broken")).unwrap();
    let o = run_install_sh(&rel, "Linux", "x86_64", &dir, &[], &tmp);
    assert!(!o.status.success());
    assert_eq!(version(&dir.join("vibelint")), "vibelint 2.0.0");
    // Even with a valid checksum, a broken executable must not replace the old one.
    fake_release(&rel, &[("vibelint-Linux-X64", b"#!/bin/sh\nexit 1\n")]);
    let o = run_install_sh(&rel, "Linux", "x86_64", &dir, &[], &tmp);
    assert!(!o.status.success());
    assert!(combined(&o).contains("could not run"), "{}", combined(&o));
    assert_eq!(version(&dir.join("vibelint")), "vibelint 2.0.0");
    let names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(
        names,
        vec!["vibelint".to_string()],
        "no staging files left behind"
    );
}

// ---------------------------------------------------------------------------
// install.ps1
// ---------------------------------------------------------------------------

// These tests execute a native Windows .exe, even when pwsh exists on Unix.
#[cfg(windows)]
mod windows {
    use super::*;

    fn run_install_ps(
        release: &Path,
        arch: &str,
        os_override: Option<&str>,
        dir: &Path,
        extra_args: &[&str],
    ) -> std::process::Output {
        let ps = find_powershell();
        let script = repo_root().join("install.ps1");
        let mut cmd = Command::new(ps);
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .args(extra_args)
            .env("VIBELINT_RELEASE_BASE_URL", file_url(release))
            .env("VIBELINT_ARCH", arch)
            .env("VIBELINT_INSTALL_DIR", dir);
        match os_override {
            Some(os) => {
                cmd.env("VIBELINT_OS", os);
            }
            None => {
                cmd.env_remove("VIBELINT_OS");
            }
        }
        cmd.output().expect("run install.ps1")
    }

    #[test]
    fn install_ps_installs_windows_x64_into_a_directory_with_spaces() {
        let t = TempDir::new("inst-ps-install");
        let rel = t.join("rel");
        let release_bin = std::fs::read(bin()).expect("compiled test binary exists");
        fake_release(&rel, &[("vibelint-Windows-X64.exe", &release_bin)]);
        let dir = t.join("Program Files Test\\Vibe Lint");
        let o = run_install_ps(&rel, "x64", Some("windows"), &dir, &[]);
        let msg = combined(&o);
        assert!(o.status.success(), "{msg}");
        assert!(msg.contains("Checksum verified"), "{msg}");
        let installed = dir.join("vibelint.exe");
        assert!(installed.is_file(), "installed exe missing: {msg}");
        let again = run_install_ps(&rel, "x64", Some("windows"), &dir, &[]);
        assert!(again.status.success(), "{}", combined(&again));
        let out = Command::new(&installed).arg("--version").output().unwrap();
        assert_eq!(
            stdout(&out).trim(),
            concat!("vibelint ", env!("CARGO_PKG_VERSION"))
        );
        assert!(
            msg.contains("not on your PATH") || msg.contains("Added the install directory"),
            "{msg}"
        );
    }

    #[test]
    fn install_ps_rejects_checksum_mismatch_and_keeps_existing_exe() {
        let t = TempDir::new("inst-ps-badsum");
        let rel = t.join("rel");
        let release_bin = std::fs::read(bin()).unwrap();
        fake_release(&rel, &[("vibelint-Windows-X64.exe", &release_bin)]);
        let dir = t.join("bin");
        std::fs::create_dir_all(&dir).unwrap();
        let existing = dir.join("vibelint.exe");
        std::fs::write(&existing, b"old-exe").unwrap();
        // Tamper after checksums were written.
        let mut bytes = release_bin;
        bytes.push(0);
        std::fs::write(rel.join("vibelint-Windows-X64.exe"), bytes).unwrap();
        let o = run_install_ps(&rel, "x64", Some("windows"), &dir, &[]);
        let msg = combined(&o);
        assert!(!o.status.success(), "{msg}");
        assert!(msg.contains("Checksum mismatch"), "{msg}");
        assert_eq!(std::fs::read(&existing).unwrap(), b"old-exe");
    }

    #[test]
    fn install_ps_handles_missing_assets_unsupported_platforms_and_help() {
        let t = TempDir::new("inst-ps-edge");
        let rel = t.join("rel");
        let release_bin = std::fs::read(bin()).unwrap();
        fake_release(&rel, &[("vibelint-Windows-X64.exe", &release_bin)]);
        let dir = t.join("bin");

        // Windows ARM64 is listed as experimental; when the asset is absent the error says so.
        let o = run_install_ps(&rel, "arm64", Some("windows"), &dir, &[]);
        let msg = combined(&o);
        assert!(!o.status.success(), "{msg}");
        assert!(
            msg.contains("No official vibelint-Windows-ARM64.exe"),
            "{msg}"
        );
        assert!(msg.contains("experimental"), "{msg}");

        // Unsupported architecture.
        let o = run_install_ps(&rel, "x86", Some("windows"), &dir, &[]);
        let msg = combined(&o);
        assert!(!o.status.success());
        assert!(msg.contains("Unsupported CPU architecture"), "{msg}");

        // Non-Windows OS is directed to install.sh.
        let o = run_install_ps(&rel, "x64", Some("linux"), &dir, &[]);
        let msg = combined(&o);
        assert!(!o.status.success());
        assert!(msg.contains("install.sh"), "{msg}");

        // Missing release mirror fails clearly.
        let o = run_install_ps(&t.join("nope"), "x64", Some("windows"), &dir, &[]);
        let msg = combined(&o);
        assert!(!o.status.success());
        assert!(msg.contains("Could not download SHA256SUMS"), "{msg}");

        // Help.
        let o = run_install_ps(&rel, "x64", Some("windows"), &dir, &["-Help"]);
        let msg = combined(&o);
        assert!(o.status.success(), "{msg}");
        assert!(
            msg.contains("VibeLint installer for Windows") && msg.contains("Uninstall"),
            "{msg}"
        );
    }
}
