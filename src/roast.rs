//! Offline, template-based "Roast My Code" engine.
//!
//! Messages are chosen only from the categories that actually match the
//! report: a roast about dead code is never shown for a report without dead
//! code. Partial or insufficient analyses use neutral, non-mocking categories.

use crate::health::HealthStatus;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const ROAST_CATALOG_VERSION: &str = "1.0";
pub const CATALOG_EN_JSON: &str = include_str!("roast/catalog_en.json");
pub const CATALOG_FA_JSON: &str = include_str!("roast/catalog_fa.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoastLanguage {
    En,
    Fa,
}

impl RoastLanguage {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "en" | "english" => Some(RoastLanguage::En),
            "fa" | "persian" | "farsi" => Some(RoastLanguage::Fa),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            RoastLanguage::En => "en",
            RoastLanguage::Fa => "fa",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoastReport {
    pub category: String,
    pub language: String,
    pub seed: u64,
    pub template_index: u32,
    pub message: String,
    pub catalog_version: String,
}

fn parse_catalog(raw: &str) -> BTreeMap<String, Vec<String>> {
    serde_json::from_str(raw).expect("embedded roast catalog is valid JSON")
}

fn catalog_en() -> &'static BTreeMap<String, Vec<String>> {
    static C: OnceLock<BTreeMap<String, Vec<String>>> = OnceLock::new();
    C.get_or_init(|| parse_catalog(CATALOG_EN_JSON))
}

fn catalog_fa() -> &'static BTreeMap<String, Vec<String>> {
    static C: OnceLock<BTreeMap<String, Vec<String>>> = OnceLock::new();
    C.get_or_init(|| parse_catalog(CATALOG_FA_JSON))
}

pub fn catalog_for(lang: RoastLanguage) -> &'static BTreeMap<String, Vec<String>> {
    match lang {
        RoastLanguage::En => catalog_en(),
        RoastLanguage::Fa => catalog_fa(),
    }
}

/// Parsed catalog embedded in HTML dashboards as JSON.
pub fn catalog_json(lang: RoastLanguage) -> &'static serde_json::Value {
    static EN: OnceLock<serde_json::Value> = OnceLock::new();
    static FA: OnceLock<serde_json::Value> = OnceLock::new();
    match lang {
        RoastLanguage::En => EN.get_or_init(|| {
            serde_json::from_str(CATALOG_EN_JSON).expect("embedded roast catalog is valid JSON")
        }),
        RoastLanguage::Fa => FA.get_or_init(|| {
            serde_json::from_str(CATALOG_FA_JSON).expect("embedded roast catalog is valid JSON")
        }),
    }
}

/// FNV-1a 32-bit hash. Mirrored in `dashboard.js` so the offline dashboard
/// picks the same message as the CLI for the same report and seed.
pub fn fnv1a32(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

pub struct RoastContext {
    pub category: &'static str,
    pub fingerprint: String,
}

fn count_rule(report: &Report, rule: &str) -> u32 {
    report
        .findings
        .iter()
        .filter(|f| f.rule_id == rule && !matches!(f.status, Status::Resolved | Status::Unknown))
        .count() as u32
}

fn is_insufficient(report: &Report) -> bool {
    match &report.health {
        Some(h) => h.status == HealthStatus::Insufficient,
        None => report.coverage.analyzed == 0 && report.findings.is_empty(),
    }
}

fn content_category(
    dead: u32,
    duplicates: u32,
    complexity: u32,
    cycles: u32,
    unused: u32,
    score: Option<u32>,
) -> &'static str {
    let total = dead + duplicates + complexity + cycles + unused;
    if total == 0 {
        return "clean";
    }
    if score.is_some_and(|s| s < 60) {
        return "low_score";
    }
    let counts = [
        ("dead", dead),
        ("duplicates", duplicates),
        ("complexity", complexity),
        ("cycles", cycles),
        ("unused_deps", unused),
    ];
    let max = counts.iter().map(|(_, n)| *n).max().unwrap_or(0);
    let mut leaders = counts
        .iter()
        .filter(|(_, n)| *n == max && max > 0)
        .map(|(name, _)| *name);
    let single_leader = leaders.next().filter(|_| leaders.next().is_none());
    if let Some(leader) = single_leader {
        if max * 100 >= total * 40 {
            return leader;
        }
    }
    if score.is_some_and(|s| s >= 90) {
        "high_score"
    } else {
        "mixed"
    }
}

/// Pick the roast category and a deterministic fingerprint of the report.
pub fn context(report: &Report) -> RoastContext {
    let dead = count_rule(report, RuleIds::DEAD001) + count_rule(report, RuleIds::DEAD002);
    let duplicates = count_rule(report, RuleIds::DUP001);
    let complexity = count_rule(report, RuleIds::CPLX001);
    let unused_deps = count_rule(report, RuleIds::DEP002);
    let cycles = count_rule(report, RuleIds::DEP001);

    let score = report.health.as_ref().and_then(|h| h.score);
    let source_files = report
        .health
        .as_ref()
        .map(|h| h.inputs.source_files)
        .unwrap_or(report.coverage.analyzed as u64);
    let score_token = score
        .map(|s| s.to_string())
        .unwrap_or_else(|| "x".to_string());
    let fingerprint = format!(
        "d{dead}-u{duplicates}-c{complexity}-y{cycles}-p{unused_deps}-s{score_token}-f{source_files}"
    );

    let partial = report.coverage.failed > 0 || report.summary.unknown > 0;
    let category = if partial {
        "partial"
    } else if is_insufficient(report) {
        "insufficient"
    } else {
        content_category(dead, duplicates, complexity, cycles, unused_deps, score)
    };
    RoastContext {
        category,
        fingerprint,
    }
}

/// Generate a deterministic roast for `report`. The same report, language
/// and seed always produce the same message; different seeds rotate through
/// the templates of the selected category.
pub fn generate(report: &Report, lang: RoastLanguage, seed: u64) -> RoastReport {
    let ctx = context(report);
    let list = catalog_for(lang)
        .get(ctx.category)
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let key = format!(
        "{}|{}|{}|{}",
        ctx.category,
        lang.as_str(),
        seed,
        ctx.fingerprint
    );
    let index = if list.is_empty() {
        0
    } else {
        fnv1a32(&key) % list.len() as u32
    };
    let message = list
        .get(index as usize)
        .cloned()
        .unwrap_or_else(|| "No roast available for this report.".to_string());
    RoastReport {
        category: ctx.category.to_string(),
        language: lang.as_str().to_string(),
        seed,
        template_index: index,
        message,
        catalog_version: ROAST_CATALOG_VERSION.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::{score_health, HealthMetrics};
    use crate::model::{Coverage, EvidenceItem, Finding, Level, Location, Mode, Side, Summary};

    fn mk_finding(rule: &str, severity: Level) -> Finding {
        let mut f = Finding {
            id: format!("T-{rule}"),
            rule_id: rule.to_string(),
            category: rule_category(rule),
            severity,
            confidence: Level::High,
            status: Status::Current,
            message: format!("{rule} fixture"),
            location: Location::file("src/a.ts", Side::Current),
            related_locations: vec![],
            evidence: vec![EvidenceItem::new("symbol", "x")],
            suggestion: "fix".to_string(),
        };
        f.id = f.compute_id();
        f
    }

    fn metrics() -> HealthMetrics {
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

    fn report(findings: Vec<Finding>, failed: u32, analyzed: u32) -> Report {
        let cov = Coverage {
            analyzed,
            failed,
            ..Default::default()
        };
        let health = score_health(
            &if analyzed == 0 {
                HealthMetrics::default()
            } else {
                metrics()
            },
            &cov,
            &findings,
            None,
            0,
        );
        let summary = Summary {
            total: findings.len() as u32,
            visible: findings.len() as u32,
            ..Default::default()
        };
        Report {
            schema_version: "1.0".to_string(),
            tool_version: "0.3.0".to_string(),
            mode: Mode::Scan,
            base_revision: None,
            coverage: cov,
            summary,
            findings,
            diagnostics: vec![],
            health: Some(health),
            roast: None,
            projects: Vec::new(),
            generated_summary: None,
            scan_stats: None,
            scope: None,
            comparison: None,
            snippets: Default::default(),
        }
    }

    #[test]
    fn catalogs_have_at_least_60_messages_each_and_all_categories() {
        for (name, cat) in [("en", catalog_en()), ("fa", catalog_fa())] {
            let total: usize = cat.values().map(|v| v.len()).sum();
            assert!(total >= 60, "{name} has only {total} messages");
            for key in [
                "dead",
                "duplicates",
                "complexity",
                "unused_deps",
                "cycles",
                "low_score",
                "high_score",
                "clean",
                "mixed",
                "partial",
                "insufficient",
            ] {
                assert!(
                    cat.get(key).map(|v| !v.is_empty()).unwrap_or(false),
                    "{name} missing category {key}"
                );
            }
        }
    }

    #[test]
    fn clean_project_gets_clean_roast() {
        let r = report(vec![], 0, 20);
        assert_eq!(context(&r).category, "clean");
        let en = generate(&r, RoastLanguage::En, 0);
        assert_eq!(en.category, "clean");
        assert!(!en.message.is_empty());
        let fa = generate(&r, RoastLanguage::Fa, 0);
        assert_eq!(fa.category, "clean");
    }

    #[test]
    fn dominant_finding_category_is_respected() {
        let dead = vec![
            mk_finding(RuleIds::DEAD001, Level::Medium),
            mk_finding(RuleIds::DEAD002, Level::Low),
            mk_finding(RuleIds::DEAD002, Level::Low),
        ];
        let r = report(dead, 0, 20);
        assert_eq!(context(&r).category, "dead");
        let d = vec![mk_finding(RuleIds::DUP001, Level::Medium)];
        let r2 = report(d, 0, 20);
        assert_eq!(context(&r2).category, "duplicates");
    }

    #[test]
    fn partial_and_failed_scans_are_never_roasted() {
        let r = report(vec![mk_finding(RuleIds::DEAD002, Level::Low)], 1, 20);
        assert_eq!(context(&r).category, "partial");
        let msg = generate(&r, RoastLanguage::En, 0);
        assert_eq!(msg.category, "partial");
        let insufficient = report(vec![], 0, 0);
        assert_eq!(context(&insufficient).category, "insufficient");
    }

    #[test]
    fn default_output_is_deterministic_and_seed_varies_selection() {
        let findings = vec![mk_finding(RuleIds::DUP001, Level::Medium)];
        let r = report(findings, 0, 20);
        let a = generate(&r, RoastLanguage::En, 0);
        let b = generate(&r, RoastLanguage::En, 0);
        assert_eq!(a.message, b.message);
        assert_eq!(a.template_index, b.template_index);
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40u64 {
            seen.insert(generate(&r, RoastLanguage::En, seed).template_index);
        }
        assert!(seen.len() > 1, "seeds should vary the selected template");
    }

    #[test]
    fn language_is_reflected_in_output() {
        let r = report(vec![mk_finding(RuleIds::CPLX001, Level::Low)], 0, 20);
        let en = generate(&r, RoastLanguage::En, 7);
        let fa = generate(&r, RoastLanguage::Fa, 7);
        assert_eq!(en.language, "en");
        assert_eq!(fa.language, "fa");
        assert_ne!(en.message, fa.message);
        assert!(fa
            .message
            .chars()
            .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)));
    }
}
