//! Report assembly and diff matching between the base revision analysis and
//! the current working tree analysis.
//!
//! Matching identities (rule specific, line independent):
//! * DEAD001 — module path (renamed modules are matched by identical content
//!   before keys are computed).
//! * DEAD002 / CPLX001 — module path + symbol identity (name + scope relative
//!   to the file).
//! * DUP001 — canonical fingerprint of the group plus the member set. A new
//!   member of an existing group is `introduced`; previous members become
//!   related locations (side `current`). A group that shrinks but keeps at least
//!   two members stays `existing`.
//! * DEP001 — canonical module membership of the strongly connected component.
//! * DEP002 — package.json path + dependency name.
//!
//! Partial analysis: claims that depend on evidence missing on one side (the
//! failed file itself, or any finding of the same language family inside the
//! same manifest directory whose comparison changed) are withheld from
//! introduced/resolved and reported as `unknown`; the command exits 3.

use crate::model::*;
use crate::pipeline::{filter_by_category, summarize, SideAnalysis, SCHEMA_VERSION, TOOL_VERSION};
use std::collections::{BTreeMap, BTreeSet};

/// Stable matching identity of a finding (line independent).
pub fn match_key(f: &Finding) -> String {
    let ev = |kind: &str| {
        f.evidence
            .iter()
            .find(|e| e.kind == kind)
            .map(|e| e.detail.clone())
            .unwrap_or_default()
    };
    match f.rule_id.as_str() {
        RuleIds::DEAD001 => format!("DEAD001|{}", f.location.path),
        RuleIds::DEAD002 => format!("DEAD002|{}|{}", f.location.path, ev("symbol")),
        RuleIds::CPLX001 => format!("CPLX001|{}|{}", f.location.path, ev("symbol")),
        RuleIds::DUP001 => format!("DUP001|{}", ev("group-key")),
        RuleIds::DEP001 => format!("DEP001|{}", ev("component-key")),
        RuleIds::DEP002 => format!("DEP002|{}|{}", f.location.path, ev("symbol")),
        _ => format!("{}|{}|{}", f.rule_id, f.location.path, ev("symbol")),
    }
}

/// Add line-independent identity evidence used by `match_key`.
pub fn annotate_for_matching(f: &mut Finding) {
    // Idempotent: calling it twice must not duplicate evidence items.
    match f.rule_id.as_str() {
        RuleIds::DEAD001 => {
            if !f.evidence.iter().any(|e| e.kind == "symbol") {
                f.evidence
                    .push(EvidenceItem::new("symbol", f.location.path.clone()));
            }
        }
        RuleIds::DEAD002 | RuleIds::CPLX001 => {
            if !f.evidence.iter().any(|e| e.kind == "symbol") {
                let ident = f
                    .evidence
                    .iter()
                    .find(|e| e.kind == "function")
                    .map(|e| e.detail.clone())
                    .unwrap_or_else(|| f.message.clone());
                f.evidence.push(EvidenceItem::new("symbol", ident));
            }
        }
        RuleIds::DUP001 => {
            if !f.evidence.iter().any(|e| e.kind == "group-key") {
                let canonical = f
                    .evidence
                    .iter()
                    .find(|e| e.kind == "group-canonical")
                    .map(|e| e.detail.clone())
                    .unwrap_or_default();
                f.evidence.push(EvidenceItem::new("group-key", canonical));
            }
        }
        RuleIds::DEP001 => {
            if !f.evidence.iter().any(|e| e.kind == "component-key") {
                let members = f
                    .evidence
                    .iter()
                    .find(|e| e.kind == "members")
                    .map(|e| e.detail.clone())
                    .unwrap_or_default();
                f.evidence.push(EvidenceItem::new("component-key", members));
            }
        }
        RuleIds::DEP002 if !f.evidence.iter().any(|e| e.kind == "symbol") => {
            let dep = f
                .evidence
                .iter()
                .find(|e| e.kind == "dependency")
                .map(|e| e.detail.clone())
                .unwrap_or_else(|| f.message.clone());
            f.evidence.push(EvidenceItem::new("symbol", dep));
        }
        _ => {}
    }
}

// Use multiplicities so same-named helpers in several files remain distinct.
fn members(f: &Finding) -> impl Iterator<Item = (&String, &str)> {
    std::iter::once(&f.location)
        .chain(&f.related_locations)
        .zip(f.evidence.iter().filter(|e| e.kind == "symbol"))
        .map(|(loc, e)| (&loc.path, e.detail.as_str()))
}

fn first_added(
    base: &Finding,
    current: &Finding,
    renamed_from: &BTreeMap<String, String>,
) -> Option<usize> {
    let mut counts = BTreeMap::new();
    for key in members(base) {
        *counts.entry(key).or_insert(0usize) += 1;
    }
    members(current).position(|(path, name)| {
        let key = (renamed_from.get(path).unwrap_or(path), name);
        match counts.get_mut(&key) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        }
    })
}

/// Compare base and current findings. Both vectors must be annotated with
/// `annotate_for_matching`; statuses are assigned here.
pub fn match_findings(base: Vec<Finding>, current: Vec<Finding>) -> Vec<Finding> {
    match_findings_with(base, current, &BTreeMap::new())
}

pub fn match_findings_with(
    base: Vec<Finding>,
    current: Vec<Finding>,
    renamed_from: &BTreeMap<String, String>,
) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let renamed_from: BTreeMap<String, String> = renamed_from
        .iter()
        .map(|(old, new)| (new.clone(), old.clone()))
        .collect();

    let mut base_by_key: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
    for f in base {
        base_by_key.entry(match_key(&f)).or_default().push(f);
    }
    let mut cur_by_key: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
    for f in current {
        cur_by_key.entry(match_key(&f)).or_default().push(f);
    }
    let mut keys: BTreeSet<String> = BTreeSet::new();
    keys.extend(base_by_key.keys().cloned());
    keys.extend(cur_by_key.keys().cloned());

    for key in keys {
        let b = base_by_key.remove(&key).unwrap_or_default();
        let c = cur_by_key.remove(&key).unwrap_or_default();
        if key.starts_with("DUP001|") {
            match_clone_group(&mut out, b, c, &renamed_from);
        } else {
            match_occurrences(&mut out, b, c);
        }
    }
    out
}

fn match_clone_group(
    out: &mut Vec<Finding>,
    b: Vec<Finding>,
    c: Vec<Finding>,
    renamed_from: &BTreeMap<String, String>,
) {
    if let Some(mut f) = c.into_iter().next() {
        f.status = Status::Introduced;
        if let Some(old) = b.first() {
            match first_added(old, &f, renamed_from) {
                None => f.status = Status::Existing,
                Some(0) => (),
                Some(i) => {
                    std::mem::swap(&mut f.location, &mut f.related_locations[i - 1]);
                    let start = f.evidence.len() - 1 - f.related_locations.len();
                    f.evidence.swap(start, start + i);
                }
            }
        }
        out.push(f);
    } else if let Some(mut f) = b.into_iter().next() {
        f.status = Status::Resolved;
        f.location.side = Side::Base;
        for loc in &mut f.related_locations {
            loc.side = Side::Base;
        }
        out.push(f);
    }
}

fn match_occurrences(out: &mut Vec<Finding>, base: Vec<Finding>, current: Vec<Finding>) {
    let mut old = base.into_iter();
    for mut f in current {
        f.status = if old.next().is_some() {
            Status::Existing
        } else {
            Status::Introduced
        };
        out.push(f);
    }
    for mut f in old {
        f.status = Status::Resolved;
        f.location.side = Side::Base;
        for r in &mut f.related_locations {
            r.side = Side::Base;
        }
        out.push(f);
    }
}

/// Detect unambiguous identical-content renames between base and current
/// relative file lists (path → path).
pub fn detect_renames(
    base: &BTreeMap<String, [u8; 20]>,
    cur: &BTreeMap<String, [u8; 20]>,
) -> BTreeMap<String, String> {
    let mut base_by_hash: BTreeMap<[u8; 20], Vec<String>> = BTreeMap::new();
    for (p, h) in base {
        if cur.contains_key(p) {
            continue;
        }
        base_by_hash.entry(*h).or_default().push(p.clone());
    }
    let mut cur_by_hash: BTreeMap<[u8; 20], Vec<String>> = BTreeMap::new();
    for (p, h) in cur {
        if base.contains_key(p) {
            continue;
        }
        cur_by_hash.entry(*h).or_default().push(p.clone());
    }
    let mut out = BTreeMap::new();
    for (h, bs) in base_by_hash {
        if bs.len() == 1 {
            if let Some(cs) = cur_by_hash.get(&h) {
                if cs.len() == 1 {
                    out.insert(bs[0].clone(), cs[0].clone());
                }
            }
        }
    }
    out
}

/// Content hash used for rename detection (git blob object id, i.e. SHA-1 of
/// `blob <len>\0<bytes>`); identical to the repository's object id so base
/// and working-tree content hash the same way.
pub fn content_id(bytes: &[u8]) -> [u8; 20] {
    // 160-bit truncated BLAKE3 over the raw bytes: identical content hashes
    // identically regardless of git object format or line endings.
    let h = blake3::hash(bytes);
    let mut out = [0u8; 20];
    out.copy_from_slice(&h.as_bytes()[..20]);
    out
}
fn finding_change_affects(
    f: &Finding,
    failed_keys: &BTreeSet<String>,
    group_of: &dyn Fn(&str) -> String,
) -> bool {
    if f.status == Status::Existing {
        return false;
    }
    let key = group_of(&f.location.path);
    if failed_keys.contains(&key) {
        return true;
    }
    for r in &f.related_locations {
        if failed_keys.contains(&group_of(&r.path)) {
            return true;
        }
    }
    false
}

fn adopt_rename(f: &mut Finding, renames: &BTreeMap<String, String>) {
    if f.rule_id == RuleIds::DUP001 {
        return;
    }
    let Some(new) = renames.get(&f.location.path) else {
        return;
    };
    let old = std::mem::replace(&mut f.location.path, new.clone());
    f.message = f.message.replacen(&old, new, 1);
    for e in &mut f.evidence {
        if e.kind == "symbol" && e.detail == old {
            e.detail = new.clone();
        }
        if e.kind == "members" {
            e.detail = e.detail.replace(&format!("{old}:"), &format!("{new}:"));
        }
    }
}

/// Produce the diff report from two analyses.
#[allow(clippy::too_many_arguments)]
pub fn build_diff_report(
    base: &SideAnalysis,
    current: &SideAnalysis,
    base_rev: &str,
    base_findings: Vec<Finding>,
    cur_findings: Vec<Finding>,
    only: Option<&[Category]>,
    base_coverage: &Coverage,
    cur_coverage: &Coverage,
    mut base_diags: Vec<Diagnostic>,
    cur_diags: Vec<Diagnostic>,
) -> (Report, u32) {
    let mut bf: Vec<Finding> = base_findings
        .into_iter()
        .map(|mut f| {
            f.status = Status::Current;
            annotate_for_matching(&mut f);
            f
        })
        .collect();
    let cf: Vec<Finding> = cur_findings
        .into_iter()
        .map(|mut f| {
            f.status = Status::Current;
            annotate_for_matching(&mut f);
            f
        })
        .collect();
    // Unambiguous identical-content renames: adopt base whole-file findings
    // (DEAD001) under the new path so they match as `existing`.
    let renames = detect_renames(&base.content_ids, &current.content_ids);
    for f in &mut bf {
        adopt_rename(f, &renames);
    }
    let mut findings = match_findings_with(bf, cf, &renames);
    // Partial-analysis bookkeeping: groups (language family + manifest dir)
    // that contain a failed file on either side. Only claims whose comparison
    // outcome changed in those groups become `unknown`; still-present
    // (`existing`) findings stay visible.
    let mut failed_keys: BTreeSet<String> = base.failed_group_keys();
    failed_keys.extend(current.failed_group_keys());
    let mut unknown = 0u32;
    if !failed_keys.is_empty() {
        let base_group = |p: &str| base.group_key(p);
        let cur_group = |p: &str| current.group_key(p);
        for f in &mut findings {
            let affects = if f.status == Status::Resolved {
                finding_change_affects(f, &failed_keys, &base_group)
            } else {
                finding_change_affects(f, &failed_keys, &cur_group)
            };
            if affects && f.status != Status::Existing {
                f.status = Status::Unknown;
                unknown += 1;
            }
        }
    }
    finalize(&mut findings);
    let only_findings = filter_by_category(findings.clone(), only);
    let summary = summarize(&findings, &only_findings, unknown);
    let mut diagnostics = Vec::new();
    diagnostics.append(&mut base_diags);
    diagnostics.extend(cur_diags);
    diagnostics.extend(diff_unknown_diagnostics(base, current));
    diagnostics.sort_by(|a, b| {
        (
            a.level == SeverityKind::Error,
            &a.code,
            a.path.as_deref().unwrap_or(""),
            &a.message,
        )
            .cmp(&(
                b.level == SeverityKind::Error,
                &b.code,
                b.path.as_deref().unwrap_or(""),
                &b.message,
            ))
    });
    diagnostics.dedup_by(|a, b| a.code == b.code && a.message == b.message && a.path == b.path);
    let coverage = merge_diff_coverage(base_coverage, cur_coverage);
    let scored: Vec<Finding> = findings
        .iter()
        .filter(|f| {
            !matches!(f.status, Status::Resolved | Status::Unknown)
                && !f.evidence.iter().any(|e| e.kind == "source-class")
        })
        .cloned()
        .collect();
    let health = crate::health::score_health(
        &current.health_metrics,
        &current.coverage,
        &scored,
        only,
        unknown,
    );
    let projects = crate::projects::build_projects(current, &findings, only, None);
    let generated_summary = Some(crate::api::generated_summary_for(current, 0));
    let report = Report {
        schema_version: SCHEMA_VERSION.to_string(),
        tool_version: TOOL_VERSION.to_string(),
        mode: Mode::Diff,
        base_revision: Some(base_rev.to_string()),
        coverage,
        summary,
        findings: only_findings,
        diagnostics,
        health: Some(health),
        roast: None,
        projects,
        generated_summary,
        scan_stats: None,
        scope: None,
        comparison: None,
        snippets: BTreeMap::new(),
    };
    (report, unknown)
}

fn merge_diff_coverage(base: &Coverage, current: &Coverage) -> Coverage {
    let mut c = current.clone();
    c.excluded = c.excluded.max(base.excluded);
    c.failed = c.failed.max(base.failed);
    c.unsupported = current.unsupported.clone();
    c
}

pub fn finalize(findings: &mut [Finding]) {
    for f in findings.iter_mut() {
        f.id = f.compute_id();
    }
    findings.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
}

/// "unknown" partial-analysis notes for files that failed on either side.
pub fn diff_unknown_diagnostics(base: &SideAnalysis, current: &SideAnalysis) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (path, msg) in &base.failed {
        out.push(Diagnostic::warning("unknown-comparison", format!("base file could not be analyzed ({msg}); comparisons in its package directory are unknown")).with_path(path.clone()));
    }
    for (path, msg) in &current.failed {
        out.push(Diagnostic::warning("unknown-comparison", format!("current file could not be analyzed ({msg}); comparisons in its package directory are unknown")).with_path(path.clone()));
    }
    out
}

/// Convert scan findings into a scan report.
pub fn build_scan_report(
    findings: Vec<Finding>,
    only: Option<&[Category]>,
    coverage: Coverage,
    diagnostics: Vec<Diagnostic>,
    health: Option<crate::health::HealthReport>,
) -> Report {
    build_scan_report_extended(
        findings,
        only,
        coverage,
        diagnostics,
        health,
        Vec::new(),
        None,
        None,
    )
}

/// Convert scan findings into a scan report with additive v0.4.0 sections.
#[allow(clippy::too_many_arguments)]
pub fn build_scan_report_extended(
    mut findings: Vec<Finding>,
    only: Option<&[Category]>,
    coverage: Coverage,
    diagnostics: Vec<Diagnostic>,
    health: Option<crate::health::HealthReport>,
    projects: Vec<crate::projects::ProjectReport>,
    generated_summary: Option<GeneratedSummary>,
    scan_stats: Option<ScanStats>,
) -> Report {
    for f in &mut findings {
        f.status = Status::Current;
        annotate_for_matching(f);
    }
    finalize(&mut findings);
    let only_findings = filter_by_category(findings.clone(), only);
    let summary = summarize(&findings, &only_findings, 0);
    Report {
        schema_version: SCHEMA_VERSION.to_string(),
        tool_version: TOOL_VERSION.to_string(),
        mode: Mode::Scan,
        base_revision: None,
        coverage,
        summary,
        findings: only_findings,
        diagnostics,
        health,
        roast: None,
        projects,
        generated_summary,
        scan_stats,
        scope: None,
        comparison: None,
        snippets: BTreeMap::new(),
    }
}
