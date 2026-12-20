#[path = "../desktop/src/scan.rs"]
mod scan;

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
