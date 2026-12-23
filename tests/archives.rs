//! Archive input tests: every supported format, signature detection, ZIP64,
//! traversal/special-entry rejection, duplicate handling, budgets, nesting,
//! Unicode and long paths, cleanup and CLI report parity.

mod common;

use common::*;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use vibelint::archive::{self, ArchiveError, ArchiveLimits};

fn sample_project(root: &Path) {
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("vibelint.toml"), "entries = [\"src/main.ts\"]\n").unwrap();
    std::fs::write(
        root.join("package.json"),
        r#"{"name":"archive-fixture","version":"1.0.0","dependencies":{"left-pad":"1.3.0"}}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("src/main.ts"),
        "import { used } from \"./used\";\nconsole.log(used(1));\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/used.ts"),
        "export function used(x: number) {\n  if (x > 0) {\n    return x + 1;\n  }\n  return 0;\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/orphan.ts"),
        "export function orphan(x: number) {\n  const a = x * 2;\n  return a + 1;\n}\n",
    )
    .unwrap();
}

fn files_under(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            files_under(&path, base, out);
        } else if entry.file_type().unwrap().is_file() {
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, std::fs::read(&path).unwrap()));
        }
    }
}

fn zip_from_dir(dir: &Path, dest: &Path, prefix: &str, zip64: bool) {
    let file = File::create(dest).unwrap();
    let mut zw = zip::ZipWriter::new(file);
    let mut files = Vec::new();
    files_under(dir, dir, &mut files);
    for (rel, bytes) in files {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(zip64);
        zw.start_file(format!("{prefix}{rel}"), options).unwrap();
        zw.write_all(&bytes).unwrap();
    }
    zw.finish().unwrap();
}

fn tar_from_dir(dir: &Path, prefix: &str) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    let mut files = Vec::new();
    files_under(dir, dir, &mut files);
    for (rel, bytes) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, format!("{prefix}{rel}"), bytes.as_slice())
            .unwrap();
    }
    builder.into_inner().unwrap()
}

fn make_tar_bytes(mut builder: tar::Builder<Vec<u8>>) -> Vec<u8> {
    builder.finish().unwrap();
    builder.into_inner().unwrap()
}

fn assert_report_shape(v: &serde_json::Value, path: &str) {
    let hits: Vec<_> = findings(v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DEAD001" && f["location"]["path"] == path)
        .collect();
    assert_eq!(hits.len(), 1, "{}", pretty(v));
}

#[test]
fn all_major_formats_scan_and_match_original_relative_paths() {
    let t = TempDir::new("archive-formats");
    let src = t.join("project");
    sample_project(&src);

    let mut formats: Vec<(PathBuf, &str)> = Vec::new();
    let zip = t.join("project.zip");
    zip_from_dir(&src, &zip, "MyProject/", false);
    formats.push((zip, "zip"));

    let zip64 = t.join("project-zip64.zip");
    zip_from_dir(&src, &zip64, "MyProject/", true);
    formats.push((zip64, "zip64"));

    let tar_bytes = tar_from_dir(&src, "MyProject/");
    let plain = t.join("project.tar");
    std::fs::write(&plain, &tar_bytes).unwrap();
    formats.push((plain, "tar"));

    let gz = t.join("project.tar.gz");
    {
        let f = File::create(&gz).unwrap();
        let mut enc = flate2::write::GzEncoder::new(f, flate2::Compression::default());
        enc.write_all(&tar_bytes).unwrap();
        enc.finish().unwrap();
    }
    formats.push((gz, "tar.gz"));

    let tgz = t.join("project.tgz");
    std::fs::copy(t.join("project.tar.gz"), &tgz).unwrap();
    formats.push((tgz, "tgz"));

    let bz2 = t.join("project.tar.bz2");
    {
        let f = File::create(&bz2).unwrap();
        let mut enc = bzip2::write::BzEncoder::new(f, bzip2::Compression::default());
        enc.write_all(&tar_bytes).unwrap();
        enc.finish().unwrap();
    }
    formats.push((bz2, "tar.bz2"));

    let xz = t.join("project.tar.xz");
    {
        let f = File::create(&xz).unwrap();
        let mut enc = xz2::write::XzEncoder::new(f, 1);
        enc.write_all(&tar_bytes).unwrap();
        enc.finish().unwrap();
    }
    formats.push((xz, "tar.xz"));

    let zst = t.join("project.tar.zst");
    {
        let f = File::create(&zst).unwrap();
        let mut enc = zstd::stream::write::Encoder::new(f, 1).unwrap();
        enc.write_all(&tar_bytes).unwrap();
        enc.finish().unwrap();
    }
    formats.push((zst, "tar.zst"));

    let single_gz = t.join("single.ts.gz");
    {
        let f = File::create(&single_gz).unwrap();
        let mut enc = flate2::write::GzEncoder::new(f, flate2::Compression::default());
        enc.write_all(b"export function lonely() {\n  return 1;\n}\n")
            .unwrap();
        enc.finish().unwrap();
    }
    formats.push((single_gz, "gzip"));

    let seven = t.join("project.7z");
    sevenz_rust2::compress_to_path(&src, &seven).unwrap();
    formats.push((seven, "7z"));

    // Signature detection must work even without a helpful extension.
    let disguised = t.join("project.bin");
    zip_from_dir(&src, &disguised, "MyProject/", false);
    formats.push((disguised, "zip"));

    let limits = ArchiveLimits::from_env();
    for (path, label) in &formats {
        let info = archive::inspect_archive(path, &limits)
            .unwrap_or_else(|e| panic!("inspect {label}: {e}"));
        assert!(!info.format.is_empty(), "{label}");
        assert!(info.compressed_size > 0, "{label}");
        let o = run(&["scan", path.to_str().unwrap(), "--format", "json"]);
        assert_eq!(code(&o), 0, "{label}: {}\n{}", stdout(&o), stderr(&o));
        let v = json(&o);
        let report = stdout(&o);
        assert!(
            !report.contains("vibelint-archive-"),
            "{label}: temporary workspace leaked into report"
        );
        if *label == "gzip" {
            assert_eq!(v["coverage"]["analyzed"], 1, "{label}: {}", pretty(&v));
            assert_eq!(v["coverage"]["languages"]["typescript"], 1, "{label}");
        } else {
            assert_report_shape(&v, "src/orphan.ts");
            let health = &v["health"];
            assert!(
                health["status"] == "scored" || health["status"] == "insufficient",
                "{label}: {}",
                pretty(&v)
            );
        }
        let diag = pretty(&v["diagnostics"]);
        assert!(diag.contains("archive"), "{label}: {diag}");
    }
}

#[test]
fn folder_and_zip_report_findings_health_and_paths_match() {
    let t = TempDir::new("archive-parity");
    let src = t.join("project");
    sample_project(&src);
    let zip = t.join("project.zip");
    zip_from_dir(&src, &zip, "MyProject/", false);

    let a = run(&["scan", src.to_str().unwrap(), "--format", "json"]);
    let b = run(&["scan", zip.to_str().unwrap(), "--format", "json"]);
    assert_eq!(code(&a), 0, "{}", stderr(&a));
    assert_eq!(code(&b), 0, "{}", stderr(&b));
    let va = json(&a);
    let vb = json(&b);
    assert_eq!(va["findings"], vb["findings"]);
    assert_eq!(va["health"]["score"], vb["health"]["score"]);
    assert_eq!(va["health"]["status"], vb["health"]["status"]);
    assert_eq!(va["coverage"]["analyzed"], vb["coverage"]["analyzed"]);
    assert_eq!(va["coverage"]["languages"], vb["coverage"]["languages"]);
    assert!(brief(&vb)
        .iter()
        .any(|(r, _, p, _)| r == "DEAD001" && p == "src/orphan.ts"));
}

#[test]
fn rar_is_detected_and_rejected_as_unsupported() {
    let t = TempDir::new("archive-rar");
    let rar = t.join("sample.rar");
    // RAR4 signature plus padding; enough for signature detection.
    std::fs::write(&rar, b"Rar!\x1a\x07\x00\x00padding").unwrap();
    assert!(archive::is_archive_path(&rar));
    let err = archive::inspect_archive(&rar, &ArchiveLimits::default()).unwrap_err();
    assert!(matches!(err, ArchiveError::Unsupported(_)), "{err}");
    assert_eq!(err.code(), "unsupported");
    let o = run(&["scan", rar.to_str().unwrap(), "--format", "json"]);
    assert_eq!(code(&o), 2);
    let e = stderr(&o);
    assert!(e.contains("RAR") || e.contains("unsupported"), "{e}");
    assert!(e.contains("hint:"), "{e}");
}

#[test]
fn zip_slip_absolute_drive_reserved_and_traversal_paths_are_rejected() {
    let bad_names = [
        "../escaped.ts",
        "a/../../escaped.ts",
        "/absolute.ts",
        "C:/drive.ts",
        "\\\\server\\share\\unc.ts",
        "dir/CON.ts",
        "trailing-dot./x.ts",
        "trailing-space /x.ts",
        "bad\u{0007}.ts",
    ];
    for (i, name) in bad_names.iter().enumerate() {
        let t = TempDir::new(&format!("archive-unsafe-{i}"));
        let path = t.join("bad.zip");
        let file = File::create(&path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        zw.start_file(
            "safe.ts",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        zw.write_all(b"export const ok = 1;\n").unwrap();
        if let Ok(()) = zw.start_file(
            name.to_string(),
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        ) {
            let _ = zw.write_all(b"export const evil = 1;\n");
        }
        let _ = zw.finish();
        // Some zip writers normalize names themselves; only assert when the
        // raw unsafe name made it into the archive.
        let raw_bytes = std::fs::read(&path).unwrap();
        let raw_name = name.as_bytes();
        let name_written = raw_bytes.windows(raw_name.len()).any(|w| w == raw_name)
            || (name.contains("\\\\") && raw_bytes.windows(12).any(|w| w == b"server/share"));
        if !name_written {
            continue;
        }
        let err = archive::open_workspace(&path, &ArchiveLimits::default()).unwrap_err();
        assert!(
            matches!(err, ArchiveError::Unsafe(_) | ArchiveError::Limit(_)),
            "{name}: {err}"
        );
        assert_eq!(err.code(), "unsafe", "{name}: {err}");
        // Nothing may be created outside the private workspace.
        assert!(!t.join("escaped.ts").exists());
        assert!(!t.join("absolute.ts").exists());
        let o = run(&["scan", path.to_str().unwrap(), "--format", "json"]);
        assert_eq!(code(&o), 2, "{name}");
    }
}

#[test]
fn gzip_slip_and_windows_reserved_names_are_always_rejected_by_normalizer() {
    let limits = ArchiveLimits::default();
    for bad in [
        "../x.ts",
        "a/../../x.ts",
        "/etc/passwd",
        "C:\\Windows\\x.ts",
        "a/CON",
        "a/NUL.txt",
        "a/trailing.",
        "a/trailing ",
        "a/stream:name",
        "a/\u{0000}x",
        "a/line\nbreak",
    ] {
        let err = archive::normalize_archive_path(bad, &limits).unwrap_err();
        assert!(
            matches!(err, ArchiveError::Unsafe(_) | ArchiveError::Limit(_)),
            "{bad:?} -> {err}"
        );
    }
    assert_eq!(
        archive::normalize_archive_path("./dir/sub/file.ts", &limits).unwrap(),
        Some("dir/sub/file.ts".to_string())
    );
    assert_eq!(
        archive::normalize_archive_path("windows\\path\\file.ts", &limits).unwrap(),
        Some("windows/path/file.ts".to_string())
    );
}

#[test]
fn duplicate_entries_keep_first_occurrence_and_zip_symlinks_are_skipped() {
    let t = TempDir::new("archive-duplicates");
    let path = t.join("dups.zip");
    // Hand-built ZIP because writers normally refuse duplicate names.
    let bytes = raw_zip(&[
        ("package.json", b"{\"name\":\"dups\"}\n", 0o100644),
        ("src/dup.ts", b"export const firstVersion = 1;\n", 0o100644),
        ("src/dup.ts", b"export const secondVersion = 2;\n", 0o100644),
        ("src/link.ts", b"../outside", 0o120777),
        ("src/real.ts", b"export const real = 3;\n", 0o100644),
    ]);
    std::fs::write(&path, bytes).unwrap();

    let ws = archive::open_workspace(&path, &ArchiveLimits::default()).unwrap();
    let dup = std::fs::read_to_string(ws.root().join("src/dup.ts")).unwrap();
    assert!(dup.contains("firstVersion"), "{dup}");
    assert!(!ws.root().join("src/link.ts").exists());
    assert!(ws
        .skipped()
        .iter()
        .any(|s| s.path == "src/dup.ts" && s.reason.contains("duplicate")));
    assert!(ws
        .skipped()
        .iter()
        .any(|s| s.path == "src/link.ts" && s.reason.contains("link")));
    let temp = ws.temp_root().to_path_buf();
    assert!(temp.exists());
    ws.cleanup().unwrap();
    assert!(!temp.exists());
}

/// Minimal stored ZIP writer that preserves every entry name and UNIX mode as
/// given (for duplicate and special-entry attack tests).
fn raw_zip(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xedb8_8320 & mask);
            }
        }
        !crc
    }
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data, mode) in entries {
        let name_b = name.as_bytes();
        let crc = crc32(data);
        let offset = out.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0x0800u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&0x031eu16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&(mode << 16).to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[test]
fn tar_links_hardlinks_and_special_files_are_skipped() {
    let t = TempDir::new("archive-tar-links");
    let path = t.join("links.tar");
    let mut builder = tar::Builder::new(Vec::new());
    let mut file_h = tar::Header::new_gnu();
    file_h.set_size(25);
    file_h.set_mode(0o644);
    file_h.set_cksum();
    builder
        .append_data(
            &mut file_h,
            "root/real.ts",
            &b"export const real = 1;\n"[..],
        )
        .unwrap();
    let mut sym = tar::Header::new_gnu();
    sym.set_entry_type(tar::EntryType::Symlink);
    sym.set_size(0);
    sym.set_mode(0o777);
    sym.set_cksum();
    builder
        .append_link(&mut sym, "root/symlink.ts", "/etc/passwd")
        .unwrap();
    let mut hard = tar::Header::new_gnu();
    hard.set_entry_type(tar::EntryType::Link);
    hard.set_size(0);
    hard.set_mode(0o644);
    hard.set_cksum();
    builder
        .append_link(&mut hard, "root/hard.ts", "root/real.ts")
        .unwrap();
    let mut fifo = tar::Header::new_gnu();
    fifo.set_entry_type(tar::EntryType::Fifo);
    fifo.set_size(0);
    fifo.set_mode(0o644);
    fifo.set_cksum();
    builder
        .append_data(&mut fifo, "root/pipe", &[][..])
        .unwrap();
    std::fs::write(&path, make_tar_bytes(builder)).unwrap();

    let ws = archive::open_workspace(&path, &ArchiveLimits::default()).unwrap();
    assert!(ws.root().join("real.ts").exists());
    assert!(!ws.root().join("symlink.ts").exists());
    assert!(!ws.root().join("hard.ts").exists());
    assert!(ws
        .skipped()
        .iter()
        .any(|s| s.path == "symlink.ts" && s.reason.contains("link")));
    assert!(ws
        .skipped()
        .iter()
        .any(|s| s.path == "hard.ts" && s.reason.contains("link")));
    assert!(ws
        .skipped()
        .iter()
        .any(|s| s.path == "pipe" && s.reason.contains("special")));
}

#[test]
fn encrypted_and_corrupted_archives_fail_cleanly() {
    let t = TempDir::new("archive-encrypted");
    let src = t.join("project");
    sample_project(&src);
    // Encrypted 7z (header encryption enabled by default in sevenz-rust2).
    let seven = t.join("secret.7z");
    sevenz_rust2::compress_to_path_encrypted(&src, &seven, "correct horse".into()).unwrap();
    let err = archive::inspect_archive(&seven, &ArchiveLimits::default()).unwrap_err();
    assert!(
        matches!(err, ArchiveError::Encrypted(_)) || err.code() == "io",
        "unexpected encrypted 7z error: {err}"
    );
    let o = run(&["scan", seven.to_str().unwrap(), "--format", "json"]);
    assert_eq!(code(&o), 2);
    assert!(!stderr(&o).is_empty());

    // Set the ZIP encryption flag in a normal archive. We do not need to
    // decrypt: the flag must be rejected before any extraction.
    let zip = t.join("flagged.zip");
    zip_from_dir(&src, &zip, "", false);
    let mut bytes = std::fs::read(&zip).unwrap();
    let mut patched = 0;
    for pos in 0..bytes.len().saturating_sub(8) {
        if &bytes[pos..pos + 4] == b"PK\x03\x04" {
            bytes[pos + 6] |= 1;
            patched += 1;
        } else if &bytes[pos..pos + 4] == b"PK\x01\x02" {
            bytes[pos + 8] |= 1;
            patched += 1;
        }
    }
    assert!(patched >= 2);
    std::fs::write(&zip, &bytes).unwrap();
    let err = archive::open_workspace(&zip, &ArchiveLimits::default()).unwrap_err();
    assert!(matches!(err, ArchiveError::Encrypted(_)), "{err}");

    // Truncated/corrupt ZIP with a valid signature.
    let broken = t.join("broken.zip");
    std::fs::write(&broken, b"PK\x03\x04this is not a complete zip").unwrap();
    let err = archive::open_workspace(&broken, &ArchiveLimits::default()).unwrap_err();
    assert!(
        matches!(err, ArchiveError::Corrupted(_) | ArchiveError::Invalid(_)),
        "{err}"
    );
    let o = run(&["scan", broken.to_str().unwrap(), "--format", "json"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("hint:"));
}

#[test]
fn archives_without_signature_or_supported_extension_are_rejected() {
    let t = TempDir::new("archive-not");
    let f = t.join("plain.zip");
    std::fs::write(&f, b"just some text, not a zip").unwrap();
    let o = run(&["scan", f.to_str().unwrap()]);
    assert_eq!(code(&o), 2);
    assert!(
        stderr(&o).contains("not a supported archive"),
        "{}",
        stderr(&o)
    );
    assert!(!archive::is_archive_path(&f));
}

#[test]
fn resource_limits_cover_entries_bytes_file_size_ratio_and_paths() {
    let t = TempDir::new("archive-limits");
    let src = t.join("project");
    std::fs::create_dir_all(src.join("src")).unwrap();
    for i in 0..8 {
        std::fs::write(
            src.join(format!("src/f{i}.ts")),
            format!("export const value{i} = {i};\n"),
        )
        .unwrap();
    }
    let zip = t.join("many.zip");
    zip_from_dir(&src, &zip, "", false);

    let l = ArchiveLimits {
        max_files: 3,
        ..Default::default()
    };
    let err = archive::open_workspace(&zip, &l).unwrap_err();
    assert!(matches!(err, ArchiveError::Limit(_)), "{err}");
    assert_eq!(err.code(), "limit");

    let l = ArchiveLimits {
        max_total_bytes: 20,
        ..Default::default()
    };
    let err = archive::open_workspace(&zip, &l).unwrap_err();
    assert!(matches!(err, ArchiveError::Limit(_)), "{err}");

    let l = ArchiveLimits {
        max_file_bytes: 8,
        ..Default::default()
    };
    let err = archive::open_workspace(&zip, &l).unwrap_err();
    assert!(matches!(err, ArchiveError::Limit(_)), "{err}");

    let l = ArchiveLimits {
        max_path_chars: 8,
        ..Default::default()
    };
    let err = archive::open_workspace(&zip, &l).unwrap_err();
    assert!(matches!(err, ArchiveError::Limit(_)), "{err}");

    // Decompression ratio bomb: > 1 MiB of zeros compresses to a few KiB.
    let bomb = t.join("bomb.zip");
    {
        let file = File::create(&bomb).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        zw.start_file(
            "huge.ts",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        let chunk = vec![b' '; 1024 * 1024];
        zw.write_all(&chunk).unwrap();
        zw.write_all(&chunk).unwrap();
        zw.finish().unwrap();
    }
    let compressed = std::fs::metadata(&bomb).unwrap().len();
    assert!(
        compressed < 100 * 1024,
        "unexpected compressed size {compressed}"
    );
    let l = ArchiveLimits {
        max_ratio: 10,
        max_total_bytes: 8 * 1024 * 1024,
        ..Default::default()
    };
    let err = archive::open_workspace(&bomb, &l).unwrap_err();
    assert!(matches!(err, ArchiveError::Limit(_)), "{err}");
    assert!(err.to_string().contains("ratio"), "{err}");

    // CLI budgets are validated and operator-controlled, not read from config.
    let a = run(&["scan", zip.to_str().unwrap(), "--archive-max-files", "2"]);
    assert_eq!(code(&a), 2);
    assert!(
        stderr(&a).contains("archive-max-files") || stderr(&a).contains("resource limit"),
        "{}",
        stderr(&a)
    );
    let b = run(&["scan", zip.to_str().unwrap(), "--archive-max-mb", "0"]);
    assert_eq!(code(&b), 2);
    assert!(stderr(&b).contains("--archive-max-mb"), "{}", stderr(&b));
    let ok = run(&[
        "scan",
        zip.to_str().unwrap(),
        "--archive-max-files",
        "100",
        "--archive-max-mb",
        "4",
        "--archive-max-ratio",
        "1000",
        "--format",
        "json",
    ]);
    assert_eq!(code(&ok), 0, "{}", stderr(&ok));
}

#[test]
fn nested_archives_follow_depth_and_share_budgets() {
    let t = TempDir::new("archive-nested");
    let inner_src = t.join("inner-src");
    std::fs::create_dir_all(inner_src.join("src")).unwrap();
    std::fs::write(
        inner_src.join("src/inner.ts"),
        "export function innerOrphan() {\n  return 41;\n}\n",
    )
    .unwrap();
    let inner_zip = t.join("inner.zip");
    zip_from_dir(&inner_src, &inner_zip, "Inner/", false);
    let outer_src = t.join("outer-src");
    std::fs::create_dir_all(outer_src.join("src")).unwrap();
    std::fs::write(
        outer_src.join("src/main.ts"),
        "export function mainThing() {\n  return 1;\n}\n",
    )
    .unwrap();
    std::fs::copy(&inner_zip, outer_src.join("inner.zip")).unwrap();
    let outer_zip = t.join("outer.zip");
    zip_from_dir(&outer_src, &outer_zip, "Outer/", false);

    let l = ArchiveLimits {
        max_depth: 0,
        ..Default::default()
    };
    let ws = archive::open_workspace(&outer_zip, &l).unwrap();
    assert!(!ws.root().join("inner.zip.extracted").exists());
    assert!(ws
        .info()
        .warnings
        .iter()
        .any(|w| w.contains("nested archive") && w.contains("depth")));
    assert!(ws.root().join("src/main.ts").exists());

    let l = ArchiveLimits {
        max_depth: 1,
        ..Default::default()
    };
    let ws = archive::open_workspace(&outer_zip, &l).unwrap();
    assert!(ws
        .root()
        .join("inner.zip.extracted/Inner/src/inner.ts")
        .exists());

    let o = run(&["scan", outer_zip.to_str().unwrap(), "--format", "json"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let v = json(&o);
    let paths = pretty(&v["findings"]);
    assert!(
        paths.contains("inner.zip.extracted/Inner/src/inner.ts"),
        "{paths}"
    );
    assert!(!paths.contains("vibelint-archive-"));
}

#[test]
fn unicode_persian_and_long_paths_roundtrip() {
    let t = TempDir::new("archive-unicode");
    let folder = "\u{067e}\u{0648}\u{0634}\u{0647}_\u{0628}\u{0633}\u{06cc}\u{0627}\u{0631}_\u{0637}\u{0648}\u{0644}\u{0627}\u{0646}\u{06cc}_\u{0628}\u{0631}\u{0627}\u{06cc}_\u{0622}\u{0632}\u{0645}\u{0627}\u{06cc}\u{0634}_\u{0645}\u{0633}\u{06cc}\u{0631}";
    let deep: String = (0..12)
        .map(|i| format!("{folder}_{i:02}"))
        .collect::<Vec<_>>()
        .join("/");
    let module = "\u{0645}\u{0627}\u{0698}\u{0648}\u{0644}.ts";
    let rel = format!("{deep}/{module}");
    assert!(
        rel.len() > 300,
        "path should exceed old MAX_PATH: {}",
        rel.len()
    );
    let project = "\u{067e}\u{0631}\u{0648}\u{0698}\u{0647}";
    let salam = "\u{0633}\u{0644}\u{0627}\u{0645} \u{062f}\u{0646}\u{06cc}\u{0627}";
    let fn_name = "\u{062a}\u{0627}\u{0628}\u{0639}_\u{0627}\u{0633}\u{062a}\u{0641}\u{0627}\u{062f}\u{0647}_\u{0646}\u{0634}\u{062f}\u{0647}";
    let source = format!("function {fn_name}() {{\n  return \"{salam}\";\n}}\n");
    let config = format!("entries = [\"{rel}\"]\n");
    let path = t.join("persian.zip");
    let file = File::create(&path).unwrap();
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zw.start_file(format!("{project}/vibelint.toml"), opts)
        .unwrap();
    zw.write_all(config.as_bytes()).unwrap();
    zw.start_file(format!("{project}/{rel}"), opts).unwrap();
    zw.write_all(source.as_bytes()).unwrap();
    zw.finish().unwrap();

    let ws = archive::open_workspace(&path, &ArchiveLimits::default()).unwrap();
    let extracted = ws.root().join(&rel);
    assert!(extracted.is_file(), "long unicode path was not extracted");
    let text = std::fs::read_to_string(&extracted).unwrap();
    assert!(text.contains(salam));

    let o = run(&["scan", path.to_str().unwrap(), "--format", "json"]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(brief(&v).first().map(|x| x.0.as_str()), Some("DEAD002"));
    assert_eq!(brief(&v).first().map(|x| x.2.as_str()), Some(rel.as_str()));
}

#[test]
fn cancellation_and_cleanup_remove_private_workspaces() {
    let t = TempDir::new("archive-cancel");
    let src = t.join("project");
    sample_project(&src);
    let zip = t.join("project.zip");
    zip_from_dir(&src, &zip, "", false);
    let temp_parent = t.join("custom-temp");
    std::fs::create_dir_all(&temp_parent).unwrap();
    let limits = ArchiveLimits {
        temp_dir: Some(temp_parent.clone()),
        ..Default::default()
    };

    let token = tokio_util::sync::CancellationToken::new();
    token.cancel();
    let res = {
        let _scope = vibelint::cancel::enter(token);
        archive::open_workspace(&zip, &limits)
    };
    assert!(
        matches!(res, Err(ArchiveError::Cancelled)),
        "{:?}",
        res.err()
    );
    assert_eq!(std::fs::read_dir(&temp_parent).unwrap().count(), 0);

    let ws = archive::open_workspace(&zip, &limits).unwrap();
    let temp_root = ws.temp_root().to_path_buf();
    assert!(temp_root.starts_with(&temp_parent));
    assert!(temp_root.join("extracted").exists());
    ws.cleanup().unwrap();
    assert!(!temp_root.exists());
    assert_eq!(std::fs::read_dir(&temp_parent).unwrap().count(), 0);

    // Drop also cleans up even when cleanup() is not called.
    let ws2 = archive::open_workspace(&zip, &limits).unwrap();
    let temp2 = ws2.temp_root().to_path_buf();
    drop(ws2);
    assert!(!temp2.exists());
}

#[test]
fn empty_archive_and_archive_without_sources_are_handled() {
    let t = TempDir::new("archive-empty");
    let empty = t.join("empty.zip");
    {
        let file = File::create(&empty).unwrap();
        let zw = zip::ZipWriter::new(file);
        zw.finish().unwrap();
    }
    let err = archive::open_workspace(&empty, &ArchiveLimits::default()).unwrap_err();
    assert!(matches!(err, ArchiveError::Empty), "{err}");
    let o = run(&["scan", empty.to_str().unwrap()]);
    assert_eq!(code(&o), 2);

    let docs = t.join("docs.zip");
    {
        let file = File::create(&docs).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        zw.start_file("README.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        zw.write_all(b"hello").unwrap();
        zw.finish().unwrap();
    }
    let ws = archive::open_workspace(&docs, &ArchiveLimits::default()).unwrap();
    assert!(ws.root().join("README.txt").exists());
}

#[test]
fn archive_limits_are_not_loaded_from_project_config() {
    let t = TempDir::new("archive-config");
    let src = t.join("project");
    sample_project(&src);
    let zip = t.join("project.zip");
    zip_from_dir(&src, &zip, "", false);
    // Unknown keys in the project's vibelint.toml are rejected by the config
    // parser; archive limits are never accepted from untrusted project files.
    let bad = t.join("bad");
    std::fs::create_dir_all(bad.join("src")).unwrap();
    std::fs::write(bad.join("src/a.ts"), "export const a = 1;\n").unwrap();
    std::fs::write(
        bad.join("vibelint.toml"),
        "[archive]\nmax_total_bytes = 999999999999\n",
    )
    .unwrap();
    let o = run(&["scan", bad.to_str().unwrap()]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("vibelint.toml"), "{}", stderr(&o));
    let _ = zip;
}

#[test]
fn gzip_single_stream_limit_and_name_handling() {
    let t = TempDir::new("archive-gzip");
    let gz = t.join("huge.ts.gz");
    {
        let f = File::create(&gz).unwrap();
        let mut enc = flate2::write::GzEncoder::new(f, flate2::Compression::best());
        let data = vec![b'x'; 2 * 1024 * 1024];
        enc.write_all(&data).unwrap();
        enc.finish().unwrap();
    }
    let l = ArchiveLimits {
        max_file_bytes: 512 * 1024,
        ..Default::default()
    };
    let err = archive::open_workspace(&gz, &l).unwrap_err();
    assert!(matches!(err, ArchiveError::Limit(_)), "{err}");
}
