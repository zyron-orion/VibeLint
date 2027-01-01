#[path = "../desktop/src/scan.rs"]
mod scan;

use std::io::Write as _;
use std::path::Path;
use std::sync::{Arc, Mutex};
use vibelint::archive::ArchiveLimits;
use vibelint::progress::ProgressEvent;

fn report_data(html: &str) -> serde_json::Value {
    let start_tag = "<script id=\"report-data\" type=\"application/json\">";
    let start = html.find(start_tag).expect("embedded report data") + start_tag.len();
    let end = html[start..].find("</script>").expect("end of report data") + start;
    serde_json::from_str(&html[start..end]).expect("report data is valid JSON")
}

fn write_zip(path: &Path, prefix: &str) {
    let file = std::fs::File::create(path).unwrap();
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let entries: &[(&str, &[u8])] = &[
        ("vibelint.toml", b"entries = [\"src/main.ts\"]\n"),
        (
            "package.json",
            b"{\"name\":\"desktop-zip\",\"main\":\"src/main.ts\"}\n",
        ),
        (
            "src/main.ts",
            b"function unusedDesktop() {\n  return 1;\n}\nconsole.log(1);\n",
        ),
        (
            "src/helper.ts",
            b"export function helper() {\n  return 2;\n}\n",
        ),
    ];
    for (rel, bytes) in entries {
        zw.start_file(format!("{prefix}{rel}"), opts).unwrap();
        zw.write_all(bytes).unwrap();
    }
    zw.finish().unwrap();
}

#[test]
fn desktop_scans_locally_and_preserves_the_last_report_on_error() {
    let root = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let dest = cache.path().join("reports/latest.html");
    let file = root.path().join("main.rs");
    std::fs::write(&file, "fn main() {}\nfn unused() {}").unwrap();
    for fa in [false, true] {
        let result = scan::generate(root.path(), &dest, fa).unwrap();
        assert_eq!(result.analyzed, 1);
        let html = std::fs::read_to_string(&dest).unwrap();
        let lang = if fa { "fa" } else { "en" };
        assert!(html.contains(&format!("dataset.locale='{lang}'")));
        assert!(html.contains("report-data"));
        let data = report_data(&html);
        assert!(
            data["scan_stats"].is_object(),
            "desktop report uses streaming scan stats"
        );
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }
    let before = std::fs::read(&dest).unwrap();
    assert_eq!(scan::generate(&file, &dest, false).err(), Some("folder"));
    std::fs::remove_file(file).unwrap();
    assert_eq!(
        scan::generate(root.path(), &dest, false).err(),
        Some("empty")
    );
    std::fs::write(root.path().join("vibelint.toml"), "broken = [").unwrap();
    assert_eq!(
        scan::generate(root.path(), &dest, false).err(),
        Some("config")
    );
    assert_eq!(std::fs::read(&dest).unwrap(), before);
}

#[test]
fn desktop_inspects_and_analyzes_archives_with_cleanup_and_parity() {
    let outer = tempfile::tempdir().unwrap();
    let zip = outer.path().join("project.zip");
    write_zip(&zip, "Project/");
    let limits = ArchiveLimits::from_env();

    // Preview metadata comes from signature inspection without extracting.
    let preview = scan::inspect(&zip, &limits).unwrap();
    assert_eq!(preview.kind, "archive");
    assert_eq!(preview.format, "zip");
    assert_eq!(preview.name, "project.zip");
    // Windows may give TempDir an 8.3 alias and macOS may symlink the temp root.
    assert_eq!(
        Path::new(&preview.path).canonicalize().unwrap(),
        zip.canonicalize().unwrap()
    );
    assert_eq!(preview.files, 4);
    assert!(preview.compressed_size.unwrap() > 0);
    assert_eq!(preview.languages.get("typescript"), Some(&2));
    assert!(
        preview.project_roots.iter().any(|r| r == "Project"),
        "{:?}",
        preview.project_roots
    );
    assert!(preview.warnings.is_empty());

    // Archive scan result matches the equivalent extracted folder scan.
    let extract_dir = outer.path().join("extracted");
    std::fs::create_dir_all(&extract_dir).unwrap();
    {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        archive.extract(&extract_dir).unwrap();
    }
    let project_dir = extract_dir.join("Project");
    let folder_dest = outer.path().join("reports/folder.html");
    let zip_dest = outer.path().join("reports/zip.html");
    let folder_out = scan::generate(&project_dir, &folder_dest, false).unwrap();
    let zip_out = scan::generate(&zip, &zip_dest, false).unwrap();
    assert_eq!(folder_out.analyzed, zip_out.analyzed);
    assert_eq!(folder_out.failed, zip_out.failed);
    assert_eq!(folder_out.findings, zip_out.findings);
    assert!(folder_out.findings >= 1);
    let folder_html = std::fs::read_to_string(&folder_dest).unwrap();
    let zip_html = std::fs::read_to_string(&zip_dest).unwrap();
    let f_data = report_data(&folder_html);
    let z_data = report_data(&zip_html);
    assert_eq!(f_data["findings"], z_data["findings"]);
    assert_eq!(f_data["health"]["score"], z_data["health"]["score"]);
    assert!(
        !zip_html.contains("vibelint-archive-"),
        "temporary workspace path must never reach the report"
    );
    assert!(z_data["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["code"] == "archive"));

    // Custom temp root must be empty after explicit cleanup.
    let temp_root = outer.path().join("archive-temp");
    std::fs::create_dir_all(&temp_root).unwrap();
    let mut custom = limits.clone();
    custom.temp_dir = Some(temp_root.clone());
    let dest = outer.path().join("reports/custom.html");
    let out = scan::analyze_with(&zip, &dest, true, &custom, None, None).unwrap();
    assert_eq!(out.findings, zip_out.findings);
    assert_eq!(std::fs::read_dir(&temp_root).unwrap().count(), 0);
    let fa_html = std::fs::read_to_string(&dest).unwrap();
    assert!(fa_html.contains("dataset.locale='fa'"));
}

#[test]
fn desktop_reports_archive_errors_and_supports_cancellation() {
    let outer = tempfile::tempdir().unwrap();
    let dest = outer.path().join("reports/latest.html");
    let limits = ArchiveLimits::from_env();

    // RAR signature: detected but explicitly unsupported.
    let rar = outer.path().join("sample.rar");
    std::fs::write(&rar, b"Rar!\x1a\x07\x00not-extractable").unwrap();
    assert_eq!(
        scan::inspect(&rar, &limits).err(),
        Some("archive-unsupported")
    );
    assert_eq!(
        scan::generate(&rar, &dest, false).err(),
        Some("archive-unsupported")
    );
    assert!(!dest.exists());

    // Encrypted 7z: explicit encrypted error, no report, temp cleaned.
    let seven_src = outer.path().join("seven-src");
    std::fs::create_dir_all(seven_src.join("src")).unwrap();
    std::fs::write(seven_src.join("src/main.rs"), "fn main() {}\n").unwrap();
    let seven = outer.path().join("secret.7z");
    sevenz_rust2::compress_to_path_encrypted(&seven_src, &seven, "password".into()).unwrap();
    let temp_root = outer.path().join("seven-temp");
    std::fs::create_dir_all(&temp_root).unwrap();
    let mut custom = limits.clone();
    custom.temp_dir = Some(temp_root.clone());
    let err = scan::inspect(&seven, &limits).err();
    assert_eq!(err, Some("archive-encrypted"));
    let err = scan::analyze_with(&seven, &dest, false, &custom, None, None).err();
    assert_eq!(err, Some("archive-encrypted"));
    assert!(!dest.exists());
    assert_eq!(std::fs::read_dir(&temp_root).unwrap().count(), 0);

    // Unsafe traversal entry: rejected before extraction.
    let unsafe_zip = outer.path().join("unsafe.zip");
    {
        let file = std::fs::File::create(&unsafe_zip).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        // The zip writer refuses `..` names, so use an absolute Windows drive name
        // and verify the normalizer rejects it through the real archive path.
        zw.start_file("C:/escaped.ts", opts).unwrap();
        zw.write_all(b"export const x = 1;\n").unwrap();
        zw.finish().unwrap();
    }
    let err = scan::analyze_with(&unsafe_zip, &dest, false, &custom, None, None).err();
    assert_eq!(err, Some("archive-unsafe"));
    assert!(!dest.exists());
    assert_eq!(std::fs::read_dir(&temp_root).unwrap().count(), 0);

    // Cancel from a real progress event (the reading phase of archive
    // extraction) must stop the job, report "cancelled", keep the previous
    // report untouched and remove the private workspace.
    let zip = outer.path().join("project.zip");
    write_zip(&zip, "Project/");
    let good = outer.path().join("reports/good.html");
    scan::generate(&zip, &good, false).unwrap();
    let previous = std::fs::read(&good).unwrap();
    let token = tokio_util::sync::CancellationToken::new();
    let token_for_events = token.clone();
    let phases = Arc::new(Mutex::new(Vec::<String>::new()));
    let phases_sink = phases.clone();
    let reporter: vibelint::progress::Reporter = Arc::new(move |event: ProgressEvent| {
        phases_sink.lock().unwrap().push(event.phase.clone());
        if event.phase == "reading" {
            token_for_events.cancel();
        }
    });
    let err = scan::analyze_with(&zip, &good, false, &custom, Some(reporter), Some(token)).err();
    assert_eq!(
        err,
        Some("cancelled"),
        "phases: {:?}",
        phases.lock().unwrap()
    );
    assert_eq!(
        std::fs::read(&good).unwrap(),
        previous,
        "cancelled job must not overwrite the last report"
    );
    assert_eq!(std::fs::read_dir(&temp_root).unwrap().count(), 0);
    let seen = phases.lock().unwrap();
    assert!(seen.iter().any(|p| p == "validating"), "{seen:?}");
    assert!(seen.iter().any(|p| p == "reading"), "{seen:?}");

    // A second cancel already completed token returns cancelled immediately without touching dest.
    let cancelled = tokio_util::sync::CancellationToken::new();
    cancelled.cancel();
    let err = scan::analyze_with(&zip, &dest, false, &custom, None, Some(cancelled)).err();
    assert_eq!(err, Some("cancelled"));
    assert!(!dest.exists());
    assert_eq!(std::fs::read_dir(&temp_root).unwrap().count(), 0);

    // Invalid/missing paths return stable codes instead of panicking.
    assert_eq!(
        scan::inspect(&outer.path().join("missing.zip"), &limits).err(),
        Some("path")
    );
    let not_archive = outer.path().join("notes.txt");
    std::fs::write(&not_archive, "hello").unwrap();
    assert_eq!(
        scan::inspect(&not_archive, &limits).err(),
        Some("archive-invalid")
    );
}

#[test]
fn compare_archive_to_folder_keeps_embedded_double_dots() {
    let d = tempfile::tempdir().unwrap();
    let current = d.path().join("current");
    std::fs::create_dir(&current).unwrap();
    let archive = d.path().join("old.zip");
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
    for file in ["main..file.py", "other.py"] {
        writer
            .start_file(file, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"print(1)\n").unwrap();
        std::fs::write(current.join(file), "print(1)\n").unwrap();
    }
    writer.finish().unwrap();
    let out = d.path().join("comparison.html");
    let options = scan::ScanOverrides {
        baseline: Some(archive),
        ..Default::default()
    };
    for changed in [0, 1] {
        if changed == 1 {
            std::fs::write(current.join("other.py"), "print(2)\n").unwrap();
        }
        scan::analyze_with_overrides(
            &current,
            &out,
            true,
            &ArchiveLimits::default(),
            None,
            None,
            &options,
        )
        .unwrap();
        let report = report_data(&std::fs::read_to_string(&out).unwrap());
        assert_eq!(report["comparison"]["changed_files"], changed);
        assert_eq!(report["comparison"]["unchanged_files"], 2 - changed);
    }
}

#[test]
fn pre_share_checks_raw_folder_and_zip_without_leaking_contents() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("app");
    std::fs::create_dir(&dir).unwrap();
    let contents = "INTERNAL_NOTE=private-fixture-only";
    std::fs::write(dir.join(".env"), contents).unwrap();
    std::fs::write(dir.join("vibelint.toml"), "invalid = [").unwrap();
    let zip = tmp.path().join("app.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
    z.start_file(".env", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(contents.as_bytes()).unwrap();
    z.finish().unwrap();
    for path in [&dir, &zip] {
        let result =
            scan::check_share(path, &ArchiveLimits::default(), None, Default::default()).unwrap();
        assert_ne!(result.report.light, "green");
        assert!(result.report.files_to_remove.iter().any(|f| f == ".env"));
        assert!(!result.descriptions.is_empty());
        assert!(!serde_json::to_string(&result)
            .unwrap()
            .contains("private-fixture-only"));
    }
    assert_eq!(std::fs::read_to_string(dir.join(".env")).unwrap(), contents);
    let token = tokio_util::sync::CancellationToken::new();
    let other = token.clone();
    let reporter = Arc::new(move |_: ProgressEvent| other.cancel());
    assert_eq!(
        scan::check_share(&dir, &ArchiveLimits::default(), Some(reporter), token).unwrap_err(),
        "cancelled"
    );
}
