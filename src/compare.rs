//! Compare two project snapshots without Git, including two archives or two
//! plain directories. Findings are matched with the same line-independent keys
//! used by Git diff, and file changes are derived from candidate content hashes.

use crate::config::Settings;
use crate::model::*;
use crate::pipeline::{filter_by_category, summarize, SCHEMA_VERSION, TOOL_VERSION};
use crate::report::{annotate_for_matching, finalize, match_findings_with};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MAX_LISTED_PATHS: usize = 1000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CompareMetrics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_score: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_grade: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_status: Option<String>,
    pub total_findings: u32,
    pub dead: u32,
    pub duplicates: u32,
    pub complexity: u32,
    pub deps: u32,
    pub files: u32,
    pub analyzed: u32,
    pub failed: u32,
    pub languages: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CompareSummary {
    pub base_label: String,
    pub current_label: String,
    pub base: CompareMetrics,
    pub current: CompareMetrics,
    /// current score minus base score (positive means improvement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_delta: Option<i32>,
    /// current total findings minus base total findings (negative means fewer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub findings_delta: Option<i32>,
    /// Findings only in the current snapshot.
    pub new_findings: u32,
    /// Findings only in the base snapshot.
    pub fixed_findings: u32,
    /// Findings present in both snapshots.
    pub remaining_findings: u32,
    pub added_files: u32,
    pub removed_files: u32,
    pub changed_files: u32,
    pub unchanged_files: u32,
    pub added_paths: Vec<String>,
    pub removed_paths: Vec<String>,
    pub changed_paths: Vec<String>,
    pub paths_truncated: bool,
    pub language_delta: BTreeMap<String, i64>,
    /// Human-readable local summary of the measured changes.
    pub impact: String,
}

fn metrics(report: &Report) -> CompareMetrics {
    let mut dead = 0;
    let mut duplicates = 0;
    let mut complexity = 0;
    let mut deps = 0;
    for f in &report.findings {
        if f.status == Status::Resolved {
            continue;
        }
        match f.category {
            Category::Dead => dead += 1,
            Category::Duplicates => duplicates += 1,
            Category::Complexity => complexity += 1,
            Category::Deps => deps += 1,
        }
    }
    let health = report.health.as_ref();
    CompareMetrics {
        health_score: health.and_then(|h| h.score),
        health_grade: health.and_then(|h| h.grade.map(|g| g.as_str().to_string())),
        health_status: health.map(|h| format!("{:?}", h.status).to_lowercase()),
        total_findings: dead + duplicates + complexity + deps,
        dead,
        duplicates,
        complexity,
        deps,
        files: report
            .scan_stats
            .as_ref()
            .map(|s| s.candidate_files as u32)
            .unwrap_or(report.coverage.analyzed + report.coverage.failed),
        analyzed: report.coverage.analyzed,
        failed: report.coverage.failed,
        languages: report.coverage.languages.clone(),
    }
}

fn content_hash(path: &Path) -> Option<blake3::Hash> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    std::io::copy(&mut file, &mut hasher).ok()?;
    Some(hasher.finalize())
}

fn path_hashes(root: &Path, paths: &BTreeSet<String>) -> BTreeMap<String, blake3::Hash> {
    let mut out = BTreeMap::new();
    for rel in paths {
        if Path::new(rel)
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            continue;
        }
        let path = root.join(rel);
        if let Some(hash) = content_hash(&path) {
            out.insert(rel.clone(), hash);
        }
    }
    out
}

fn push_limited(list: &mut Vec<String>, value: String, truncated: &mut bool) {
    if list.len() < MAX_LISTED_PATHS {
        list.push(value);
    } else {
        *truncated = true;
    }
}

fn impact_text(s: &CompareSummary) -> String {
    let mut parts: Vec<String> = Vec::new();
    match (s.base.health_score, s.current.health_score) {
        (Some(b), Some(c)) => parts.push(format!(
            "Health score {} -> {} ({:+}).",
            b,
            c,
            c as i32 - b as i32
        )),
        (None, Some(c)) => parts.push(format!("Health score now {c} (base was not scored).")),
        (Some(b), None) => parts.push(format!(
            "Health score was {b}; current snapshot is not scored."
        )),
        (None, None) => {
            parts.push("Neither snapshot has enough analyzable data for a health score.".into())
        }
    }
    let delta = s.current.total_findings as i32 - s.base.total_findings as i32;
    parts.push(format!(
        "Findings {} -> {} ({:+}): {} new, {} fixed, {} remaining.",
        s.base.total_findings,
        s.current.total_findings,
        delta,
        s.new_findings,
        s.fixed_findings,
        s.remaining_findings
    ));
    parts.push(format!(
        "Files: {} added, {} removed, {} changed, {} unchanged.",
        s.added_files, s.removed_files, s.changed_files, s.unchanged_files
    ));
    if let Some(lang) = s
        .language_delta
        .iter()
        .filter(|(_, d)| **d != 0)
        .max_by_key(|(_, d)| d.abs())
    {
        parts.push(format!(
            "Largest language shift: {} ({:+} analyzed files).",
            lang.0, lang.1
        ));
    }
    parts.join(" ")
}

/// Options that control snapshot comparison.
#[derive(Debug, Clone, Copy, Default)]
pub struct CompareOptions<'a> {
    pub only: Option<&'a [Category]>,
    pub threads: Option<usize>,
    pub memory_bytes: usize,
    pub suppress_snippets: bool,
}

/// Compare two directories that have already been opened (archives are
/// extracted by the caller before this call). Returns a `Mode::Compare` report.
pub fn compare_paths(
    base_root: &Path,
    current_root: &Path,
    base_label: &str,
    current_label: &str,
    settings: Settings,
    options: CompareOptions<'_>,
) -> Report {
    let CompareOptions {
        only,
        threads,
        memory_bytes,
        suppress_snippets,
    } = options;
    crate::progress::emit_message("comparing", "analyzing base snapshot");
    let mut base_plan = crate::api::plan_scan_stream(base_root, &settings);
    base_plan.root_name = base_label.to_string();
    let base_paths: BTreeSet<String> = base_plan.candidates.iter().map(|c| c.0.clone()).collect();
    let base_report =
        crate::api::finish_scan_stream(base_plan, settings.clone(), only, threads, memory_bytes);
    crate::progress::emit_message("comparing", "analyzing current snapshot");
    let mut cur_plan = crate::api::plan_scan_stream(current_root, &settings);
    cur_plan.root_name = current_label.to_string();
    let cur_paths: BTreeSet<String> = cur_plan.candidates.iter().map(|c| c.0.clone()).collect();
    let cur_report =
        crate::api::finish_scan_stream(cur_plan, settings.clone(), only, threads, memory_bytes);

    let base_hashes = path_hashes(base_root, &base_paths);
    let cur_hashes = path_hashes(current_root, &cur_paths);
    let mut added_paths = Vec::new();
    let mut removed_paths = Vec::new();
    let mut changed_paths = Vec::new();
    let mut paths_truncated = false;
    let mut unchanged_files = 0u32;
    let mut added_files = 0u32;
    let mut removed_files = 0u32;
    let mut changed_files = 0u32;
    for p in &cur_paths {
        match base_paths.contains(p) {
            false => {
                added_files += 1;
                push_limited(&mut added_paths, p.clone(), &mut paths_truncated)
            }
            true => match (base_hashes.get(p), cur_hashes.get(p)) {
                (Some(a), Some(b)) if a == b => unchanged_files += 1,
                _ => {
                    changed_files += 1;
                    push_limited(&mut changed_paths, p.clone(), &mut paths_truncated)
                }
            },
        }
    }
    for p in &base_paths {
        if !cur_paths.contains(p) {
            removed_files += 1;
            push_limited(&mut removed_paths, p.clone(), &mut paths_truncated);
        }
    }
    added_paths.sort();
    removed_paths.sort();
    changed_paths.sort();

    // Findings from scan reports are annotated and finalized; strip resolved
    // statuses (none) and match them line-independently.
    let mut base_findings = base_report.findings.clone();
    let mut cur_findings = cur_report.findings.clone();
    for f in &mut base_findings {
        f.status = Status::Current;
        annotate_for_matching(f);
    }
    for f in &mut cur_findings {
        f.status = Status::Current;
        annotate_for_matching(f);
    }
    let mut matched = match_findings_with(base_findings, cur_findings, &BTreeMap::new());
    // Persist only findings for the requested categories.
    matched = filter_by_category(matched, only);
    finalize(&mut matched);
    let summary = summarize(&matched, &matched, 0);
    let new_findings = matched
        .iter()
        .filter(|f| f.status == Status::Introduced)
        .count() as u32;
    let fixed_findings = matched
        .iter()
        .filter(|f| f.status == Status::Resolved)
        .count() as u32;
    let remaining_findings = matched
        .iter()
        .filter(|f| f.status == Status::Existing)
        .count() as u32;

    let base_metrics = metrics(&base_report);
    let cur_metrics = metrics(&cur_report);
    let health_delta = match (base_metrics.health_score, cur_metrics.health_score) {
        (Some(b), Some(c)) => Some(c as i32 - b as i32),
        _ => None,
    };
    let findings_delta =
        Some(cur_metrics.total_findings as i32 - base_metrics.total_findings as i32);
    let mut language_delta: BTreeMap<String, i64> = BTreeMap::new();
    let langs: BTreeSet<String> = base_metrics
        .languages
        .keys()
        .chain(cur_metrics.languages.keys())
        .cloned()
        .collect();
    for lang in langs {
        let b = base_metrics.languages.get(&lang).copied().unwrap_or(0) as i64;
        let c = cur_metrics.languages.get(&lang).copied().unwrap_or(0) as i64;
        if b != c {
            language_delta.insert(lang, c - b);
        }
    }
    let mut summary_struct = CompareSummary {
        base_label: base_label.to_string(),
        current_label: current_label.to_string(),
        base: base_metrics,
        current: cur_metrics,
        health_delta,
        findings_delta,
        new_findings,
        fixed_findings,
        remaining_findings,
        added_files,
        removed_files,
        changed_files,
        unchanged_files,
        added_paths,
        removed_paths,
        changed_paths,
        paths_truncated,
        language_delta,
        impact: String::new(),
    };
    summary_struct.impact = impact_text(&summary_struct);

    let mut diagnostics = cur_report.diagnostics.clone();
    diagnostics.push(Diagnostic::warning(
        "compare",
        format!(
            "compared `{}` with `{}` without Git: {} new, {} fixed, {} remaining finding(s); {} added, {} removed, {} changed file(s)",
            base_label,
            current_label,
            summary_struct.new_findings,
            summary_struct.fixed_findings,
            summary_struct.remaining_findings,
            summary_struct.added_files,
            summary_struct.removed_files,
            summary_struct.changed_files
        ),
    ));
    let mut report = Report {
        schema_version: SCHEMA_VERSION.to_string(),
        tool_version: TOOL_VERSION.to_string(),
        mode: Mode::Compare,
        base_revision: Some(format!("{base_label} -> {current_label}")),
        coverage: cur_report.coverage.clone(),
        summary,
        findings: matched,
        diagnostics,
        health: cur_report.health.clone(),
        roast: None,
        projects: cur_report.projects.clone(),
        generated_summary: cur_report.generated_summary.clone(),
        scan_stats: cur_report.scan_stats.clone(),
        scope: cur_report.scope.clone(),
        comparison: Some(summary_struct),
        snippets: if suppress_snippets {
            BTreeMap::new()
        } else {
            cur_report.snippets.clone()
        },
    };
    let _ = &mut report;
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impact_text_reports_the_real_delta() {
        let s = CompareSummary {
            base: CompareMetrics {
                health_score: Some(72),
                total_findings: 12,
                ..Default::default()
            },
            current: CompareMetrics {
                health_score: Some(93),
                total_findings: 5,
                ..Default::default()
            },
            new_findings: 1,
            fixed_findings: 4,
            remaining_findings: 4,
            added_files: 2,
            removed_files: 1,
            changed_files: 3,
            ..Default::default()
        };
        let text = impact_text(&s);
        assert!(text.contains("72 -> 93"));
        assert!(text.contains("-7"));
    }
}
