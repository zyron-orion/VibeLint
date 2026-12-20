use serde::Serialize;
use std::{io::Write, path::Path};
use vibelint::{api, config::Settings, html};

#[derive(Serialize)]
pub struct Outcome {
    pub analyzed: u32,
    pub failed: u32,
    pub findings: usize,
    pub opened: bool,
    pub report: String,
}

// Only this app-owned path is ever sent to the OS file association.
pub fn generate(root: &Path, dest: &Path, fa: bool) -> Result<Outcome, &'static str> {
    if !root.is_absolute() || !root.is_dir() || root.parent().is_none() {
        return Err("folder");
    }
    std::fs::read_dir(root).map_err(|_| "folder")?;
    let settings = Settings::load(root, None).map_err(|_| "config")?;
    let plan = api::plan_scan(root, &settings);
    let report = api::finish_scan(plan, settings, None, None);
    if report.coverage.analyzed == 0 && report.coverage.failed == 0 {
        return Err("empty");
    }
    let content = html::render_localized(&report, Some(fa));
    let dir = dest.parent().ok_or("save")?;
    std::fs::create_dir_all(dir).map_err(|_| "save")?;
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| "save")?;
    file.write_all(content.as_bytes()).map_err(|_| "save")?;
    file.persist(dest).map_err(|_| "save")?;
    Ok(Outcome {
        analyzed: report.coverage.analyzed,
        failed: report.coverage.failed,
        findings: report.findings.len(),
        opened: false,
        report: dest.display().to_string(),
    })
}
