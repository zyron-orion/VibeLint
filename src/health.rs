//! Deterministic, explainable project health score (algorithm `health-v1.0`).
//!
//! The model is documented in `docs/health-score.md`. Every input is derived
//! from the existing analysis side (logical line count, function facts, clone
//! eligibility, dependency graph sizes) and the visible findings, so the same
//! tree and settings always produce the same score.

use crate::model::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

pub const HEALTH_ALGORITHM_VERSION: &str = "1.0";
pub const MIN_LOGICAL_LINES: u64 = 30;
pub const PARTIAL_SCORE_CAP: u32 = 94;
pub const SMOOTHING: f64 = 10.0;
/// Below this share of discovered files actually analyzed (when files were
/// excluded/skipped), the score is provisional and capped like partial analysis.
pub const MIN_COVERAGE_RATIO: f64 = 0.5;

pub const CATEGORY_WEIGHTS: [(Category, u32); 4] = [
    (Category::Dead, 30),
    (Category::Duplicates, 20),
    (Category::Complexity, 20),
    (Category::Deps, 30),
];

const DISCLAIMER: &str = "The health score is an indicator of the issues VibeLint can detect in the analyzed files. It is not a guarantee of correctness, security, performance or overall software quality.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthGrade {
    APlus,
    A,
    B,
    C,
    D,
    F,
}

impl HealthGrade {
    pub fn as_str(self) -> &'static str {
        match self {
            HealthGrade::APlus => "A+",
            HealthGrade::A => "A",
            HealthGrade::B => "B",
            HealthGrade::C => "C",
            HealthGrade::D => "D",
            HealthGrade::F => "F",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HealthGrade::APlus => "Excellent",
            HealthGrade::A => "Great",
            HealthGrade::B => "Good",
            HealthGrade::C => "Needs improvement",
            HealthGrade::D => "Poor",
            HealthGrade::F => "Critical",
        }
    }

    pub fn from_score(score: u32) -> Self {
        match score {
            95..=100 => HealthGrade::APlus,
            90..=94 => HealthGrade::A,
            80..=89 => HealthGrade::B,
            70..=79 => HealthGrade::C,
            60..=69 => HealthGrade::D,
            _ => HealthGrade::F,
        }
    }
}

impl<'de> Deserialize<'de> for HealthGrade {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        match raw.as_str() {
            "A+" => Ok(HealthGrade::APlus),
            "A" => Ok(HealthGrade::A),
            "B" => Ok(HealthGrade::B),
            "C" => Ok(HealthGrade::C),
            "D" => Ok(HealthGrade::D),
            "F" => Ok(HealthGrade::F),
            other => Err(serde::de::Error::custom(format!(
                "unknown health grade `{other}`"
            ))),
        }
    }
}

impl Serialize for HealthGrade {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    Scored,
    Partial,
    Insufficient,
}

#[derive(Debug, Clone, Default)]
pub struct HealthMetrics {
    pub source_files: u64,
    pub logical_lines: u64,
    pub functions: u64,
    pub clone_eligible_functions: u64,
    pub cycle_capable_modules: u64,
    pub measurable_dependencies: u64,
    pub unmeasurable_dep_packages: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthInputs {
    pub analyzed_files: u32,
    pub source_files: u64,
    pub excluded_files: u32,
    pub failed_files: u32,
    pub logical_lines: u64,
    pub functions: u64,
    pub clone_eligible_functions: u64,
    pub cycle_capable_modules: u64,
    pub measurable_dependencies: u64,
    pub unmeasurable_dep_packages: u64,
    pub languages: BTreeMap<String, u32>,
    /// analyzed / (analyzed + failed + excluded), rounded to 3 decimals.
    pub coverage_ratio: f64,
    /// failed / (analyzed + failed), rounded to 3 decimals.
    pub failed_ratio: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthRuleScore {
    pub rule_id: String,
    pub applicable: bool,
    pub findings: u32,
    pub weighted_findings: f64,
    pub units: u64,
    pub unit_name: String,
    pub smoothing: f64,
    pub density: f64,
    pub saturation: f64,
    pub score: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCategory {
    pub category: Category,
    pub applicable: bool,
    pub score: Option<u32>,
    pub grade: Option<HealthGrade>,
    pub weight: u32,
    pub contribution: u32,
    pub findings: u32,
    pub rules: Vec<HealthRuleScore>,
    pub explanation: String,
    pub suggestions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthReport {
    pub algorithm_version: String,
    pub status: HealthStatus,
    pub score: Option<u32>,
    pub grade: Option<HealthGrade>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grade_label: Option<String>,
    pub provisional: bool,
    pub categories: Vec<HealthCategory>,
    pub inputs: HealthInputs,
    pub notes: Vec<String>,
    pub disclaimer: String,
}

struct RuleSpec {
    rule: &'static str,
    within: u32,
    saturation: f64,
    unit_name: &'static str,
}

const RULES: [RuleSpec; 6] = [
    RuleSpec {
        rule: RuleIds::DEAD001,
        within: 55,
        saturation: 0.25,
        unit_name: "modules",
    },
    RuleSpec {
        rule: RuleIds::DEAD002,
        within: 45,
        saturation: 0.35,
        unit_name: "functions",
    },
    RuleSpec {
        rule: RuleIds::DUP001,
        within: 100,
        saturation: 0.30,
        unit_name: "clone-eligible functions",
    },
    RuleSpec {
        rule: RuleIds::CPLX001,
        within: 100,
        saturation: 0.20,
        unit_name: "functions",
    },
    RuleSpec {
        rule: RuleIds::DEP001,
        within: 55,
        saturation: 0.20,
        unit_name: "cycle-capable modules",
    },
    RuleSpec {
        rule: RuleIds::DEP002,
        within: 45,
        saturation: 0.50,
        unit_name: "measurable dependencies",
    },
];

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn severity_weight(level: Level) -> f64 {
    match level {
        Level::Low => 1.0,
        Level::Medium => 2.5,
        Level::High => 4.0,
    }
}

fn confidence_multiplier(level: Level) -> f64 {
    match level {
        Level::Low => 0.5,
        Level::Medium => 0.75,
        Level::High => 1.0,
    }
}

fn evidence_detail<'a>(f: &'a Finding, kind: &str) -> Option<&'a str> {
    f.evidence
        .iter()
        .find(|e| e.kind == kind)
        .map(|e| e.detail.as_str())
}

fn int_after(text: &str, marker: &str) -> Option<u32> {
    let rest = text.split_once(marker)?.1.trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// How much one finding counts inside its rule's weighted burden.
pub fn finding_magnitude(f: &Finding) -> f64 {
    match f.rule_id.as_str() {
        RuleIds::DUP001 => f.related_locations.len().max(1) as f64,
        RuleIds::CPLX001 => {
            let Some(detail) = evidence_detail(f, "complexity") else {
                return 1.0;
            };
            let score = int_after(detail, "score ").unwrap_or(0);
            let limit = int_after(detail, "above ").unwrap_or(0);
            if score == 0 || limit == 0 {
                1.0
            } else {
                (score as f64 / limit as f64).clamp(1.0, 3.0)
            }
        }
        RuleIds::DEP001 => {
            let members = 1 + f.related_locations.len();
            (members as f64 / 2.0).clamp(1.0, 5.0)
        }
        _ => 1.0,
    }
}

/// Weighted burden of one finding: severity x confidence x magnitude.
pub fn finding_weight(f: &Finding) -> f64 {
    severity_weight(f.severity) * confidence_multiplier(f.confidence) * finding_magnitude(f)
}

/// Heuristic logical line count: non-blank lines that do not start with a
/// line-comment or block-comment marker (`//`, `/*`, `*`, `*/`, or `#` for
/// Python). Documentation strings and inline trailing comments are counted.
pub fn count_logical_lines(path: &str, text: &str) -> u64 {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let hash_comments = matches!(ext.as_str(), "py" | "pyi");
    text.lines()
        .filter(|line| {
            let t = line.trim();
            if t.is_empty() {
                return false;
            }
            if t.starts_with("//")
                || t.starts_with("/*")
                || t.starts_with('*')
                || t.starts_with("*/")
            {
                return false;
            }
            !(hash_comments && t.starts_with('#'))
        })
        .count() as u64
}

fn units_for(rule: &str, m: &HealthMetrics) -> u64 {
    match rule {
        RuleIds::DEAD001 => m.source_files,
        RuleIds::DEAD002 => m.functions,
        RuleIds::DUP001 => m.clone_eligible_functions,
        RuleIds::CPLX001 => m.functions,
        RuleIds::DEP001 => m.cycle_capable_modules,
        RuleIds::DEP002 => m.measurable_dependencies,
        _ => 0,
    }
}

fn incomplete_note(rule: &str, m: &HealthMetrics) -> Option<String> {
    match rule {
        RuleIds::DEAD001 if m.source_files == 0 => Some("no analyzed source modules".to_string()),
        RuleIds::DEAD002 | RuleIds::CPLX001 if m.functions == 0 => {
            Some("no functions were found in analyzed source files".to_string())
        }
        RuleIds::DUP001 if m.clone_eligible_functions == 0 => {
            Some("no function body reached the clone-eligibility token threshold".to_string())
        }
        RuleIds::DEP001 if m.cycle_capable_modules < 2 => Some(format!(
            "fewer than two cycle-capable modules ({} measured)",
            m.cycle_capable_modules
        )),
        RuleIds::DEP002 if m.measurable_dependencies == 0 => {
            if m.unmeasurable_dep_packages > 0 {
                Some(format!(
                    "import evidence is incomplete for {} package(s), so unused dependencies cannot be measured",
                    m.unmeasurable_dep_packages
                ))
            } else {
                Some("no measurable direct runtime dependencies in package.json".to_string())
            }
        }
        _ => None,
    }
}

fn category_for_rule(rule: &str) -> Category {
    rule_category(rule)
}

fn rule_scores(
    m: &HealthMetrics,
    findings: &[Finding],
    enabled: &dyn Fn(Category) -> bool,
) -> Vec<HealthRuleScore> {
    RULES
        .iter()
        .map(|spec| {
            let category = category_for_rule(spec.rule);
            let units = units_for(spec.rule, m);
            let matching: Vec<&Finding> = findings
                .iter()
                .filter(|f| {
                    f.rule_id == spec.rule
                        && !matches!(f.status, Status::Resolved | Status::Unknown)
                })
                .collect();
            let count = matching.len() as u32;
            let weighted = matching.iter().map(|f| finding_weight(f)).sum::<f64>();
            let weighted_rounded = round2(weighted);
            let raw_density = weighted / (units as f64 + SMOOTHING);
            let density = round3(raw_density);
            let note = if !enabled(category) {
                Some("disabled by --only".to_string())
            } else {
                incomplete_note(spec.rule, m)
            };
            let applicable = note.is_none();
            let score = if applicable {
                let ratio = (raw_density / spec.saturation).clamp(0.0, 1.0);
                Some((100.0 * (1.0 - ratio)).round() as u32)
            } else {
                None
            };
            HealthRuleScore {
                rule_id: spec.rule.to_string(),
                applicable,
                findings: count,
                weighted_findings: weighted_rounded,
                units,
                unit_name: spec.unit_name.to_string(),
                smoothing: SMOOTHING,
                density,
                saturation: spec.saturation,
                score,
                note,
            }
        })
        .collect()
}

fn rule_findings(rules: &[HealthRuleScore], rule: &str) -> u32 {
    rules
        .iter()
        .find(|r| r.rule_id == rule)
        .map(|r| r.findings)
        .unwrap_or(0)
}

fn any_applicable(rules: &[HealthRuleScore]) -> bool {
    rules.iter().any(|r| r.applicable)
}

fn push_clean_note(out: &mut Vec<String>, rules: &[HealthRuleScore], message: &str) {
    if out.is_empty() && any_applicable(rules) {
        out.push(message.to_string());
    }
}

fn dead_suggestions(rules: &[HealthRuleScore]) -> Vec<String> {
    let mut out = Vec::new();
    let modules = rule_findings(rules, RuleIds::DEAD001);
    let functions = rule_findings(rules, RuleIds::DEAD002);
    if modules > 0 {
        out.push(format!(
            "Remove or reconnect {modules} unreachable module(s) after checking dynamic entry points."
        ));
    }
    if functions > 0 {
        out.push(format!(
            "Delete {functions} unreferenced function(s) or restore their call sites."
        ));
    }
    push_clean_note(
        &mut out,
        rules,
        "No dead-code findings in the measured scope.",
    );
    out
}

fn duplicates_suggestions(rules: &[HealthRuleScore]) -> Vec<String> {
    let mut out = Vec::new();
    let groups = rule_findings(rules, RuleIds::DUP001);
    if groups > 0 {
        out.push(format!(
            "Extract {groups} duplicate group(s) into one shared helper and compare their behavior first."
        ));
    }
    push_clean_note(
        &mut out,
        rules,
        "No structural duplicates in the measured function bodies.",
    );
    out
}

fn complexity_suggestions(rules: &[HealthRuleScore]) -> Vec<String> {
    let mut out = Vec::new();
    let complex = rule_findings(rules, RuleIds::CPLX001);
    if complex > 0 {
        out.push(format!(
            "Split {complex} function(s) above the complexity limit into smaller helpers."
        ));
    }
    push_clean_note(
        &mut out,
        rules,
        "No function exceeds the configured complexity limit.",
    );
    out
}

fn deps_suggestions(rules: &[HealthRuleScore]) -> Vec<String> {
    let mut out = Vec::new();
    let cycles = rule_findings(rules, RuleIds::DEP001);
    let unused = rule_findings(rules, RuleIds::DEP002);
    if cycles > 0 {
        out.push(format!(
            "Break {cycles} runtime dependency cycle(s) by moving shared code into a third module."
        ));
    }
    if unused > 0 {
        out.push(format!(
            "Remove or actually import {unused} potentially unused direct dependenc(ies)."
        ));
    }
    push_clean_note(
        &mut out,
        rules,
        "No dependency cycles or unused direct dependencies were reported.",
    );
    out
}

fn suggestions_for(category: Category, rules: &[HealthRuleScore]) -> Vec<String> {
    match category {
        Category::Dead => dead_suggestions(rules),
        Category::Duplicates => duplicates_suggestions(rules),
        Category::Complexity => complexity_suggestions(rules),
        Category::Deps => deps_suggestions(rules),
    }
}

fn category_explanation(
    category: Category,
    rules: &[HealthRuleScore],
    score: Option<u32>,
    disabled: bool,
) -> String {
    if disabled {
        return format!(
            "{} is not applicable: disabled by --only, so it is excluded from the overall score.",
            category.as_str()
        );
    }
    let applicable: Vec<&HealthRuleScore> = rules.iter().filter(|r| r.applicable).collect();
    if applicable.is_empty() {
        let reasons: Vec<String> = rules
            .iter()
            .filter_map(|r| r.note.clone().map(|n| format!("{}: {}", r.rule_id, n)))
            .collect();
        return format!(
            "{} is not applicable: {}.",
            category.as_str(),
            if reasons.is_empty() {
                "no measurable units".to_string()
            } else {
                reasons.join("; ")
            }
        );
    }
    let parts: Vec<String> = applicable
        .iter()
        .map(|r| {
            format!(
                "{}: {} finding(s), weighted burden {:.2} over {} {} (+{:.0} smoothing) = density {:.3}; saturation {:.2} -> {}/100",
                r.rule_id,
                r.findings,
                r.weighted_findings,
                r.units,
                r.unit_name,
                r.smoothing,
                r.density,
                r.saturation,
                r.score.unwrap_or(0)
            )
        })
        .collect();
    format!(
        "{} score {}/100. {}",
        category.as_str(),
        score.unwrap_or(0),
        parts.join(". ")
    )
}

fn allocate_contributions(raw: &[f64], target: u32) -> Vec<u32> {
    let n = raw.len();
    if n == 0 {
        return Vec::new();
    }
    let mut out: Vec<u32> = raw.iter().map(|v| v.floor().max(0.0) as u32).collect();
    let sum: i64 = out.iter().map(|&x| x as i64).sum();
    let diff = target as i64 - sum;
    if diff > 0 {
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| {
            let ra = raw[a] - raw[a].floor();
            let rb = raw[b] - raw[b].floor();
            rb.partial_cmp(&ra)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        let mut left = diff as usize;
        let mut idx = 0usize;
        while left > 0 {
            out[order[idx % n]] += 1;
            left -= 1;
            idx += 1;
        }
    } else if diff < 0 {
        let mut need = (-diff) as usize;
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| {
            let ra = raw[a] - raw[a].floor();
            let rb = raw[b] - raw[b].floor();
            ra.partial_cmp(&rb)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        let max_steps = n * 64 + 64;
        let mut steps = 0usize;
        while need > 0 && steps < max_steps {
            let i = order[steps % n];
            if out[i] > 0 {
                out[i] -= 1;
                need -= 1;
            }
            steps += 1;
        }
    }
    out
}

fn rule_within(rule: &str) -> u32 {
    RULES
        .iter()
        .find(|s| s.rule == rule)
        .map(|s| s.within)
        .unwrap_or(100)
}

fn category_score(cat_rules: &[HealthRuleScore]) -> Option<u32> {
    let applicable: Vec<&HealthRuleScore> = cat_rules.iter().filter(|r| r.applicable).collect();
    if applicable.is_empty() {
        return None;
    }
    let total_w: u32 = applicable.iter().map(|r| rule_within(&r.rule_id)).sum();
    let sum: f64 = applicable
        .iter()
        .map(|r| r.score.unwrap_or(0) as f64 * rule_within(&r.rule_id) as f64)
        .sum();
    Some(((sum / total_w as f64).round() as u32).min(100))
}

fn coverage_ratios(coverage: &Coverage) -> (f64, f64) {
    let analyzed = coverage.analyzed as f64;
    let failed = coverage.failed as f64;
    let excluded = coverage.excluded as f64;
    let discovered = analyzed + failed + excluded;
    let coverage_ratio = if discovered > 0.0 {
        (analyzed / discovered * 1000.0).round() / 1000.0
    } else {
        0.0
    };
    let in_scope = analyzed + failed;
    let failed_ratio = if in_scope > 0.0 {
        (failed / in_scope * 1000.0).round() / 1000.0
    } else {
        0.0
    };
    (coverage_ratio, failed_ratio)
}

fn low_coverage(coverage: &Coverage) -> bool {
    let (ratio, _) = coverage_ratios(coverage);
    coverage.excluded > 0 && coverage.analyzed > 0 && ratio < MIN_COVERAGE_RATIO
}

fn build_inputs(metrics: &HealthMetrics, coverage: &Coverage) -> HealthInputs {
    let (coverage_ratio, failed_ratio) = coverage_ratios(coverage);
    HealthInputs {
        analyzed_files: coverage.analyzed,
        source_files: metrics.source_files,
        excluded_files: coverage.excluded,
        failed_files: coverage.failed,
        logical_lines: metrics.logical_lines,
        functions: metrics.functions,
        clone_eligible_functions: metrics.clone_eligible_functions,
        cycle_capable_modules: metrics.cycle_capable_modules,
        measurable_dependencies: metrics.measurable_dependencies,
        unmeasurable_dep_packages: metrics.unmeasurable_dep_packages,
        languages: coverage.languages.clone(),
        coverage_ratio,
        failed_ratio,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_category(
    category: Category,
    weight: u32,
    rules: &[HealthRuleScore],
    disabled: bool,
    notes: &mut Vec<String>,
) -> (HealthCategory, Option<u32>) {
    let cat_rules: Vec<HealthRuleScore> = rules
        .iter()
        .filter(|r| category_for_rule(&r.rule_id) == category)
        .cloned()
        .collect();
    let cat_score = category_score(&cat_rules);
    if disabled {
        notes.push(format!(
            "Category `{}` is disabled by --only and excluded from the overall score.",
            category.as_str()
        ));
    }
    let entry = HealthCategory {
        category,
        applicable: cat_rules.iter().any(|r| r.applicable),
        score: cat_score,
        grade: cat_score.map(HealthGrade::from_score),
        weight,
        contribution: 0,
        findings: cat_rules.iter().map(|r| r.findings).sum(),
        explanation: category_explanation(category, &cat_rules, cat_score, disabled),
        suggestions: suggestions_for(category, &cat_rules),
        rules: cat_rules,
    };
    (entry, cat_score)
}

fn build_categories(
    rules: &[HealthRuleScore],
    enabled: &dyn Fn(Category) -> bool,
    notes: &mut Vec<String>,
) -> (Vec<HealthCategory>, Vec<f64>, Vec<u32>) {
    let mut categories = Vec::new();
    let mut raw = Vec::new();
    let mut weights = Vec::new();
    for (category, weight) in CATEGORY_WEIGHTS {
        let (entry, cat_score) = build_category(category, weight, rules, !enabled(category), notes);
        categories.push(entry);
        if let Some(score) = cat_score {
            raw.push(score as f64 * weight as f64);
            weights.push(weight);
        }
    }
    (categories, raw, weights)
}

fn insufficient_reasons(
    metrics: &HealthMetrics,
    coverage: &Coverage,
    has_scored: bool,
) -> Vec<String> {
    let mut reasons = Vec::new();
    if metrics.source_files == 0 {
        let reason = if coverage.failed > 0 {
            format!(
                "all {} analyzed candidate file(s) failed to parse",
                coverage.failed
            )
        } else {
            "no supported source files were analyzed".to_string()
        };
        reasons.push(reason);
    }
    if metrics.source_files > 0 && metrics.logical_lines < MIN_LOGICAL_LINES {
        reasons.push(format!(
            "only {} logical line(s) were analyzed; at least {} are required for a meaningful score",
            metrics.logical_lines, MIN_LOGICAL_LINES
        ));
    }
    if !has_scored && reasons.is_empty() {
        reasons
            .push("no category has measurable data (check --only and analyzed units)".to_string());
    }
    reasons
}

fn mark_insufficient(report: &mut HealthReport, reasons: &[String], mut notes: Vec<String>) {
    notes.extend(reasons.iter().map(|r| format!("Insufficient data: {r}.")));
    for cat in &mut report.categories {
        if cat.applicable {
            cat.applicable = false;
            cat.explanation = format!(
                "Not scored because the project has insufficient analyzable data: {}.",
                reasons.join("; ")
            );
        }
        cat.score = None;
        cat.grade = None;
        cat.contribution = 0;
    }
    report.status = HealthStatus::Insufficient;
    report.notes = notes;
}

fn push_partial_notes(coverage: &Coverage, unknown_comparisons: u32, notes: &mut Vec<String>) {
    if coverage.failed > 0 {
        notes.push(format!(
            "Analysis was partial ({} file(s) could not be analyzed); the score is provisional and capped at {}.",
            coverage.failed, PARTIAL_SCORE_CAP
        ));
    }
    if unknown_comparisons > 0 {
        notes.push(format!(
            "{} diff comparison(s) are unknown because analysis was partial; the score is provisional and capped at {}.",
            unknown_comparisons, PARTIAL_SCORE_CAP
        ));
    }
    if low_coverage(coverage) {
        let (ratio, _) = coverage_ratios(coverage);
        notes.push(format!(
            "Low coverage: only {:.0}% of discovered files were analyzed ({} excluded/skipped); the score is provisional and capped at {}.",
            ratio * 100.0,
            coverage.excluded,
            PARTIAL_SCORE_CAP
        ));
    }
}

fn apply_overall(
    report: &mut HealthReport,
    raw: &[f64],
    weights: &[u32],
    coverage: &Coverage,
    unknown_comparisons: u32,
) {
    let total_weight: f64 = weights.iter().map(|&w| w as f64).sum();
    let raw_scaled: Vec<f64> = raw.iter().map(|score_w| score_w / total_weight).collect();
    let raw_sum: f64 = raw_scaled.iter().sum();
    let partial = coverage.failed > 0 || unknown_comparisons > 0 || low_coverage(coverage);
    if partial {
        push_partial_notes(coverage, unknown_comparisons, &mut report.notes);
    }
    let mut overall = (raw_sum.round() as u32).min(100);
    if partial {
        overall = overall.min(PARTIAL_SCORE_CAP);
    }
    let contributions = allocate_contributions(&raw_scaled, overall);
    let mut idx = 0usize;
    for cat in &mut report.categories {
        if cat.score.is_some() {
            cat.contribution = contributions.get(idx).copied().unwrap_or(0);
            idx += 1;
        } else {
            cat.contribution = 0;
        }
    }
    report.status = if partial {
        HealthStatus::Partial
    } else {
        HealthStatus::Scored
    };
    report.score = Some(overall);
    report.grade = Some(HealthGrade::from_score(overall));
    report.grade_label = report.grade.map(|g| g.label().to_string());
    report.provisional = partial;
}

/// Compute the health report from the analyzed metrics, coverage and
/// current-state findings. `only` lists enabled categories (`None` = all).
/// `unknown_comparisons` is the number of diff comparisons hidden by partial
/// analysis; any value above zero makes the score provisional.
pub fn score_health(
    metrics: &HealthMetrics,
    coverage: &Coverage,
    findings: &[Finding],
    only: Option<&[Category]>,
    unknown_comparisons: u32,
) -> HealthReport {
    let enabled = |c: Category| only.is_none_or(|cats| cats.contains(&c));
    let rules = rule_scores(metrics, findings, &enabled);
    let mut notes: Vec<String> = Vec::new();
    let (categories, raw, weights) = build_categories(&rules, &enabled, &mut notes);
    if coverage.excluded > 0 {
        notes.push(format!(
            "{} file(s) were excluded by ignore rules or configuration and are not part of the score.",
            coverage.excluded
        ));
    }
    if metrics.unmeasurable_dep_packages > 0 {
        notes.push(format!(
            "{} package(s) with dependencies were skipped by DEP002 because their import evidence is incomplete.",
            metrics.unmeasurable_dep_packages
        ));
    }
    let reasons = insufficient_reasons(metrics, coverage, !raw.is_empty());
    let mut report = HealthReport {
        algorithm_version: HEALTH_ALGORITHM_VERSION.to_string(),
        status: HealthStatus::Insufficient,
        score: None,
        grade: None,
        grade_label: None,
        provisional: false,
        categories,
        inputs: build_inputs(metrics, coverage),
        notes: Vec::new(),
        disclaimer: DISCLAIMER.to_string(),
    };
    if !reasons.is_empty() {
        mark_insufficient(&mut report, &reasons, notes);
        return report;
    }
    report.notes = notes;
    apply_overall(&mut report, &raw, &weights, coverage, unknown_comparisons);
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(rule: &str, severity: Level, confidence: Level) -> Finding {
        Finding {
            id: format!("T-{rule}"),
            rule_id: rule.to_string(),
            category: rule_category(rule),
            severity,
            confidence,
            status: Status::Current,
            message: format!("{rule} finding"),
            location: Location::file("src/a.ts", Side::Current),
            related_locations: vec![],
            evidence: vec![EvidenceItem::new("symbol", "s")],
            suggestion: "fix".to_string(),
        }
    }

    fn coverage_for(files: u32) -> Coverage {
        Coverage {
            analyzed: files,
            ..Default::default()
        }
    }

    fn clean_metrics() -> HealthMetrics {
        HealthMetrics {
            source_files: 20,
            logical_lines: 400,
            functions: 40,
            clone_eligible_functions: 30,
            cycle_capable_modules: 20,
            measurable_dependencies: 4,
            unmeasurable_dep_packages: 0,
        }
    }

    #[test]
    fn clean_project_scores_100_with_grade_a_plus() {
        let h = score_health(&clean_metrics(), &coverage_for(20), &[], None, 0);
        assert_eq!(h.status, HealthStatus::Scored);
        assert_eq!(h.score, Some(100));
        assert_eq!(h.grade, Some(HealthGrade::APlus));
        assert_eq!(h.categories.len(), 4);
        assert_eq!(
            h.categories.iter().map(|c| c.contribution).sum::<u32>(),
            100
        );
    }

    #[test]
    fn empty_project_is_insufficient_not_100() {
        let h = score_health(
            &HealthMetrics::default(),
            &Coverage::default(),
            &[],
            None,
            0,
        );
        assert_eq!(h.status, HealthStatus::Insufficient);
        assert_eq!(h.score, None);
        assert_eq!(h.grade, None);
        assert!(h.categories.iter().all(|c| c.score.is_none()));
    }

    #[test]
    fn tiny_project_is_insufficient() {
        let m = HealthMetrics {
            logical_lines: 12,
            ..clean_metrics()
        };
        let h = score_health(&m, &coverage_for(2), &[], None, 0);
        assert_eq!(h.status, HealthStatus::Insufficient);
        assert_eq!(h.score, None);
    }

    #[test]
    fn grade_boundaries() {
        assert_eq!(HealthGrade::from_score(100), HealthGrade::APlus);
        assert_eq!(HealthGrade::from_score(95), HealthGrade::APlus);
        assert_eq!(HealthGrade::from_score(94), HealthGrade::A);
        assert_eq!(HealthGrade::from_score(90), HealthGrade::A);
        assert_eq!(HealthGrade::from_score(89), HealthGrade::B);
        assert_eq!(HealthGrade::from_score(80), HealthGrade::B);
        assert_eq!(HealthGrade::from_score(79), HealthGrade::C);
        assert_eq!(HealthGrade::from_score(70), HealthGrade::C);
        assert_eq!(HealthGrade::from_score(69), HealthGrade::D);
        assert_eq!(HealthGrade::from_score(60), HealthGrade::D);
        assert_eq!(HealthGrade::from_score(59), HealthGrade::F);
        assert_eq!(HealthGrade::from_score(0), HealthGrade::F);
    }

    #[test]
    fn partial_analysis_is_provisional_and_capped_at_94() {
        let mut cov = coverage_for(20);
        cov.failed = 1;
        let h = score_health(&clean_metrics(), &cov, &[], None, 0);
        assert_eq!(h.status, HealthStatus::Partial);
        assert!(h.provisional);
        assert_eq!(h.score, Some(94));
        assert_eq!(h.grade, Some(HealthGrade::A));
        assert!(h.notes.iter().any(|n| n.contains("capped at 94")));
    }

    #[test]
    fn disabled_categories_are_not_applicable() {
        let h = score_health(
            &clean_metrics(),
            &coverage_for(20),
            &[],
            Some(&[Category::Dead]),
            0,
        );
        let dead = h
            .categories
            .iter()
            .find(|c| c.category == Category::Dead)
            .unwrap();
        assert!(dead.applicable);
        assert_eq!(dead.contribution, 100);
        for cat in h.categories.iter().filter(|c| c.category != Category::Dead) {
            assert!(!cat.applicable);
            assert!(cat.score.is_none());
            assert_eq!(cat.contribution, 0);
        }
        assert_eq!(h.score, Some(100));
    }

    #[test]
    fn size_awareness_large_and_small_with_same_rate_score_similarly() {
        let small = HealthMetrics {
            source_files: 10,
            logical_lines: 300,
            functions: 20,
            clone_eligible_functions: 10,
            cycle_capable_modules: 10,
            measurable_dependencies: 2,
            ..Default::default()
        };
        let large = HealthMetrics {
            source_files: 100,
            logical_lines: 3000,
            functions: 200,
            clone_eligible_functions: 100,
            cycle_capable_modules: 100,
            measurable_dependencies: 20,
            ..Default::default()
        };
        let dead_small = vec![finding(RuleIds::DEAD002, Level::Low, Level::Medium); 2];
        let dead_large = vec![finding(RuleIds::DEAD002, Level::Low, Level::Medium); 20];
        let hs = score_health(&small, &coverage_for(10), &dead_small, None, 0);
        let hl = score_health(&large, &coverage_for(100), &dead_large, None, 0);
        let ss = hs.score.unwrap() as i64;
        let sl = hl.score.unwrap() as i64;
        assert!((ss - sl).abs() <= 2, "small={ss} large={sl}");
        assert!(ss < 100);
    }

    #[test]
    fn duplicate_groups_weight_extra_members() {
        let mut group = finding(RuleIds::DUP001, Level::Medium, Level::High);
        group.related_locations = vec![
            Location::file("src/b.ts", Side::Current),
            Location::file("src/c.ts", Side::Current),
        ];
        assert_eq!(
            finding_magnitude(&group),
            2.0,
            "one extra copy per additional member"
        );
        let single = finding(RuleIds::DUP001, Level::Medium, Level::High);
        assert_eq!(finding_magnitude(&single), 1.0);
    }

    #[test]
    fn complexity_magnitude_scales_with_score_over_limit() {
        let mut f = finding(RuleIds::CPLX001, Level::Low, Level::High);
        f.evidence[0] = EvidenceItem::new(
            "complexity",
            "cyclomatic score 25 (threshold: strictly above 10 is reported)",
        );
        assert_eq!(finding_magnitude(&f), 2.5);
    }

    #[test]
    fn contributions_always_sum_to_overall_score() {
        let findings = vec![
            finding(RuleIds::DEAD001, Level::Medium, Level::Medium),
            finding(RuleIds::DEAD002, Level::Low, Level::Medium),
            finding(RuleIds::DUP001, Level::Medium, Level::High),
            finding(RuleIds::CPLX001, Level::Low, Level::High),
            finding(RuleIds::DEP001, Level::Medium, Level::High),
            finding(RuleIds::DEP002, Level::Low, Level::Medium),
        ];
        let h = score_health(&clean_metrics(), &coverage_for(20), &findings, None, 0);
        let sum: u32 = h.categories.iter().map(|c| c.contribution).sum();
        assert_eq!(Some(sum), h.score);
        assert!(h.score.unwrap() < 100);
    }

    #[test]
    fn scoring_is_deterministic() {
        let findings = vec![
            finding(RuleIds::DEAD002, Level::Low, Level::Medium),
            finding(RuleIds::DUP001, Level::Medium, Level::High),
        ];
        let a = score_health(&clean_metrics(), &coverage_for(20), &findings, None, 0);
        let b = score_health(&clean_metrics(), &coverage_for(20), &findings, None, 0);
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
    }

    #[test]
    fn severity_weighting_changes_the_score() {
        let metrics = clean_metrics();
        let score_for = |level: Level| {
            let f = vec![finding(RuleIds::DUP001, level, Level::High); 2];
            score_health(&metrics, &coverage_for(20), &f, None, 0)
                .score
                .unwrap()
        };
        let low = score_for(Level::Low);
        let medium = score_for(Level::Medium);
        let high = score_for(Level::High);
        assert!(
            low > medium && medium > high,
            "low={low} medium={medium} high={high}"
        );
        assert!(low < 100);
    }

    #[test]
    fn logical_lines_ignore_blank_and_comment_lines() {
        let src =
            "// comment\n\nfn main() {\n  let x = 1; /* inline */\n}\n/* block\n * line\n */\n";
        assert_eq!(count_logical_lines("src/main.rs", src), 3);
        let py = "# comment\n\ndef f():\n    return 1\n";
        assert_eq!(count_logical_lines("a.py", py), 2);
    }
}
