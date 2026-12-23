//! Locally generated SVG badges for README files. No external services, no
//! scripts, no remote resources; output is deterministic and XML-escaped.

use crate::health::{HealthReport, HealthStatus};
use crate::model::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeKind {
    Health,
    Grade,
    Dead,
    Duplicates,
    Complexity,
    Deps,
}

impl BadgeKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "health" | "score" => Some(BadgeKind::Health),
            "grade" => Some(BadgeKind::Grade),
            "dead" | "dead-code" | "deadcode" => Some(BadgeKind::Dead),
            "duplicates" | "duplicate" | "dup" => Some(BadgeKind::Duplicates),
            "complexity" | "cplx" => Some(BadgeKind::Complexity),
            "deps" | "dependencies" => Some(BadgeKind::Deps),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            BadgeKind::Health => "health",
            BadgeKind::Grade => "grade",
            BadgeKind::Dead => "dead",
            BadgeKind::Duplicates => "duplicates",
            BadgeKind::Complexity => "complexity",
            BadgeKind::Deps => "deps",
        }
    }
}

/// XML-escape text for element content and attribute values.
pub fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

const INK: &str = "#241B16";
const CREAM: &str = "#FFF8EF";
const ORANGE: &str = "#EA580C";
const GREEN: &str = "#15803D";
const GREY: &str = "#57534E";
const RED: &str = "#B91C1C";

fn width_estimate(text: &str, size: f32) -> f32 {
    text.chars().map(|_| size * 0.62).sum()
}

/// Count findings for `rules` that still describe the current tree
/// (excludes resolved and unknown diff states). Shared by cards and badges.
pub fn count_findings(report: &Report, rules: &[&str]) -> u32 {
    report
        .findings
        .iter()
        .filter(|f| {
            rules.iter().any(|r| f.rule_id == *r)
                && !matches!(f.status, Status::Resolved | Status::Unknown)
        })
        .count() as u32
}

fn badge_svg(left: &str, right: &str, right_color: &str, title: &str) -> String {
    let size = 11.0f32;
    let left_w = (width_estimate(left, size) + 20.0).ceil();
    let right_w = (width_estimate(right, size) + 20.0).ceil();
    let total = left_w + right_w;
    let left_cx = left_w / 2.0;
    let right_cx = left_w + right_w / 2.0;
    let title_esc = escape_xml(title);
    let left_esc = escape_xml(left);
    let right_esc = escape_xml(right);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total:.0}\" height=\"28\" viewBox=\"0 0 {total:.0} 28\" role=\"img\" aria-label=\"{title_esc}\"><title>{title_esc}</title><clipPath id=\"vl-badge-clip\"><rect width=\"{total:.0}\" height=\"28\" rx=\"7\"/></clipPath><g clip-path=\"url(#vl-badge-clip)\"><rect width=\"{left_w:.0}\" height=\"28\" fill=\"{INK}\"/><rect x=\"{left_w:.0}\" width=\"{right_w:.0}\" height=\"28\" fill=\"{right_color}\"/></g><g font-family=\"Verdana, 'DejaVu Sans', Geneva, sans-serif\" font-size=\"{size}\" font-weight=\"600\" fill=\"{CREAM}\" text-anchor=\"middle\"><text x=\"{left_cx:.1}\" y=\"18.5\">{left_esc}</text><text x=\"{right_cx:.1}\" y=\"18.5\">{right_esc}</text></g></svg>\n"
    )
}

struct HealthState {
    score: Option<u32>,
    grade: Option<String>,
    suffix: &'static str,
    mark: &'static str,
}

fn health_state(h: Option<&HealthReport>) -> HealthState {
    let Some(h) = h.filter(|h| h.status != HealthStatus::Insufficient) else {
        return HealthState {
            score: None,
            grade: None,
            suffix: " (insufficient data)",
            mark: "",
        };
    };
    let provisional = h.provisional;
    HealthState {
        score: Some(h.score.unwrap_or(0)),
        grade: Some(
            h.grade
                .map(|g| g.as_str().to_string())
                .unwrap_or_else(|| "n/a".to_string()),
        ),
        suffix: if provisional { " (provisional)" } else { "" },
        mark: if provisional { "~" } else { "" },
    }
}

fn grade_color(grade: &str) -> &'static str {
    match grade {
        "A+" | "A" => GREEN,
        "B" | "C" => ORANGE,
        "D" | "F" => RED,
        _ => GREY,
    }
}

fn health_badge(state: &HealthState) -> String {
    let Some(score) = state.score else {
        return badge_svg(
            "VibeLint",
            "insufficient data",
            GREY,
            "VibeLint health: insufficient data",
        );
    };
    let grade = state.grade.as_deref().unwrap_or("n/a");
    let right = format!("{score}/100");
    let title = format!(
        "VibeLint health: {score}/100 (grade {grade}){}",
        state.suffix
    );
    badge_svg("VibeLint", &right, grade_color(grade), &title)
}

fn grade_badge(state: &HealthState) -> String {
    let Some(grade) = state.grade.as_deref() else {
        return badge_svg("Code Health", "n/a", GREY, "Code health: insufficient data");
    };
    let right = format!("{}{grade}", state.mark);
    let title = format!("Code health: grade {grade}{}", state.suffix);
    badge_svg("Code Health", &right, grade_color(grade), &title)
}

fn count_badge(report: &Report, label: &str, noun: &str, rules: &[&str]) -> String {
    let n = count_findings(report, rules);
    let color = if n == 0 { GREEN } else { ORANGE };
    badge_svg(label, &n.to_string(), color, &format!("{noun}: {n}"))
}

/// Render one badge for `report`.
pub fn render_badge(report: &Report, kind: BadgeKind) -> String {
    let state = health_state(report.health.as_ref());
    match kind {
        BadgeKind::Health => health_badge(&state),
        BadgeKind::Grade => grade_badge(&state),
        BadgeKind::Dead => count_badge(
            report,
            "Dead Code",
            "Dead code findings",
            &[RuleIds::DEAD001, RuleIds::DEAD002],
        ),
        BadgeKind::Duplicates => {
            count_badge(report, "Duplicates", "Duplicate groups", &[RuleIds::DUP001])
        }
        BadgeKind::Complexity => count_badge(
            report,
            "Complexity",
            "Complex functions",
            &[RuleIds::CPLX001],
        ),
        BadgeKind::Deps => count_badge(
            report,
            "Dependencies",
            "Dependency issues",
            &[RuleIds::DEP001, RuleIds::DEP002],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::{score_health, HealthMetrics};

    fn report_with(metrics: HealthMetrics, findings: Vec<Finding>, cov: Coverage) -> Report {
        let health = score_health(&metrics, &cov, &findings, None, 0);
        let summary = Summary {
            total: findings.len() as u32,
            visible: findings.len() as u32,
            ..Default::default()
        };
        Report {
            schema_version: "1.0".into(),
            tool_version: "0.3.0".into(),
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

    fn clean() -> Report {
        report_with(
            HealthMetrics {
                source_files: 10,
                logical_lines: 200,
                functions: 20,
                clone_eligible_functions: 13,
                cycle_capable_modules: 10,
                measurable_dependencies: 2,
                ..Default::default()
            },
            vec![],
            Coverage {
                analyzed: 10,
                ..Default::default()
            },
        )
    }

    #[test]
    fn health_badge_is_valid_svg_with_title_and_no_script() {
        let svg = render_badge(&clean(), BadgeKind::Health);
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.contains("width=\""));
        assert!(svg.contains("<title>"));
        assert!(svg.contains(">100/100<"));
        assert!(svg.contains("VibeLint"));
        assert!(!svg.contains("<script"));
        assert!(!svg.contains("href="));
        assert!(!svg.contains("url(http"));
        let lower = svg.to_lowercase();
        assert!(!lower.contains("<script"));
    }

    #[test]
    fn badge_is_deterministic() {
        for kind in [
            BadgeKind::Health,
            BadgeKind::Grade,
            BadgeKind::Dead,
            BadgeKind::Duplicates,
            BadgeKind::Complexity,
            BadgeKind::Deps,
        ] {
            assert_eq!(render_badge(&clean(), kind), render_badge(&clean(), kind));
        }
    }

    #[test]
    fn insufficient_data_badge_says_so_instead_of_100() {
        let mut r = clean();
        r.health = Some(score_health(
            &HealthMetrics::default(),
            &Coverage::default(),
            &[],
            None,
            0,
        ));
        let svg = render_badge(&r, BadgeKind::Health);
        assert!(svg.contains("insufficient data"));
        assert!(!svg.contains("100/100"));
        let g = render_badge(&r, BadgeKind::Grade);
        assert!(g.contains("n/a"));
    }

    #[test]
    fn xml_escaping_handles_special_characters() {
        assert_eq!(
            escape_xml("<a & \"b\">'"),
            "&lt;a &amp; &quot;b&quot;&gt;&apos;"
        );
    }
}
