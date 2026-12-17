//! CPLX001: cyclomatic complexity approximation per function.
//!
//! Score = 1 + one per `if`, loop (`for`, `while`, `loop`, `do`), `catch`,
//! conditional expression (`?:`, Rust `match`-free `if` expressions,
//! `matches!`), non-default switch/`case` arm, non-fallback `match` arm
//! (wildcard `_`, binding `other`, or the last arm), and short-circuit `&&`
//! / `||`. Nested function bodies (closures, inner functions, arrow
//! functions, function expressions, class methods) are excluded from their
//! parent: their bodies are attributed to their own function.

use crate::model::*;
use crate::pipeline::SideAnalysis;

pub fn rule_cplx001(side: &SideAnalysis) -> Vec<Finding> {
    let max = side.settings.max_complexity;
    let mut findings = Vec::new();
    for (path, facts) in &side.files {
        let Some(lang) = facts.language() else {
            continue;
        };
        for f in facts.functions() {
            if f.cyclomatic <= max {
                continue;
            }
            let evidence = vec![
                EvidenceItem::new("complexity", format!("cyclomatic score {} (threshold: strictly above {max} is reported)", f.cyclomatic)),
                EvidenceItem::new("counting", "1 + if + loops + catch + conditional expressions + non-default switch cases + non-fallback match arms + short-circuit && / ||; nested function bodies excluded".to_string()),
                EvidenceItem::new("language", lang.as_str().to_string()),
                EvidenceItem::new("function", format!("`{}` in scope `{}`", f.name, f.scope)),
                EvidenceItem::new("symbol", crate::rules::symbol_id(path, &f.name, &f.scope)),
            ];
            findings.push(Finding {
                id: String::new(),
                rule_id: RuleIds::CPLX001.to_string(),
                category: Category::Complexity,
                severity: Level::Low,
                confidence: Level::High,
                status: Status::Current,
                message: format!("function `{}` has cyclomatic complexity {} (limit {})", f.name, f.cyclomatic, max),
                location: Location { path: path.clone(), side: Side::Current, line: f.line, column: f.column },
                related_locations: vec![],
                evidence,
                suggestion: "extract well-named branches into small helper functions or replace nested conditionals with early returns; then re-run the scan to confirm the score is at or below the limit".to_string(),
            });
        }
    }
    findings
}
