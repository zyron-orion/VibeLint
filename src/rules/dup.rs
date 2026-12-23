//! DUP001: structural duplicate function bodies.
//!
//! Candidates are grouped by the hash of their canonical token sequence, then
//! verified by exact canonical equality (hash collisions never become
//! findings). Every group is reported once; the
//! finding at the lexicographically first member lists every other member in
//! `related_locations`, and all members share the same evidence. Token
//! counting: every canonical token counts as significant except grouping
//! punctuation `( ) , ; : => -> ?` (see `clone_hash::is_insignificant`);
//! comments, whitespace and formatting never produce tokens. The default
//! threshold is 20 significant tokens per function.

use crate::model::*;
use crate::pipeline::SideAnalysis;
use std::collections::BTreeMap;

pub struct CloneGroup {
    pub family: &'static str,
    pub canonical: String,
    pub tokens: u32,
    pub hash: String,
    /// Members as (path, function name, scope, line, column), sorted.
    pub members: Vec<CloneMember>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CloneMember {
    pub path: String,
    pub line: u32,
    pub column: u32,
    pub name: String,
    pub scope: String,
}

/// Compute verified duplicate groups for one side.
pub fn clone_groups(side: &SideAnalysis) -> Vec<CloneGroup> {
    let min_tokens = side.settings.min_clone_tokens;
    // Group by (family, project, hash) first, then verify canonical equality.
    // Scoping per project prevents identical boilerplate in unrelated
    // applications of a monorepo from becoming one duplicate finding.
    type CloneBucket = Vec<(CloneMember, String)>;
    let mut by_hash: BTreeMap<(&'static str, String, String), CloneBucket> = BTreeMap::new();
    for (path, facts) in &side.files {
        let Some(lang) = facts.language() else {
            continue;
        };
        let family = lang.family();
        let project = side.project_for(path);
        for f in facts.functions() {
            let Some(c) = &f.clone else { continue };
            if !c.eligible(min_tokens) {
                continue;
            }
            let member = CloneMember {
                path: path.clone(),
                line: f.line,
                column: f.column,
                name: if c.name.is_empty() {
                    f.name.clone()
                } else {
                    c.name.clone()
                },
                scope: if c.scope.is_empty() {
                    f.scope.clone()
                } else {
                    c.scope.clone()
                },
            };
            by_hash
                .entry((family, project.clone(), c.hash.clone()))
                .or_default()
                .push((member, c.canonical.clone()));
        }
    }
    let mut groups: Vec<CloneGroup> = Vec::new();
    for ((family, _project, hash), raw_members) in by_hash {
        // Verify canonical equality: partition by the exact canonical stream.
        // Equal canonical streams always have equal significant-token counts.
        let mut by_canonical: BTreeMap<String, Vec<CloneMember>> = BTreeMap::new();
        for (m, canonical) in raw_members {
            by_canonical.entry(canonical).or_default().push(m);
        }
        for (canonical, mut members) in by_canonical {
            members.sort();
            members.dedup();
            if members.len() < 2 {
                continue;
            }
            let tokens = members
                .iter()
                .filter_map(|m| {
                    side.files.get(&m.path).and_then(|f| {
                        f.functions()
                            .iter()
                            .find(|ff| {
                                ff.line == m.line && ff.column == m.column && ff.name == m.name
                            })
                            .and_then(|ff| ff.clone.as_ref())
                            .map(|c| c.tokens)
                    })
                })
                .max()
                .unwrap_or(0);
            groups.push(CloneGroup {
                family,
                canonical,
                tokens,
                hash: hash.clone(),
                members,
            });
        }
    }
    groups.sort_by(|a, b| {
        let ka = (
            a.family,
            a.members.first().map(|m| m.path.as_str()).unwrap_or(""),
            a.members.first().map(|m| m.line).unwrap_or(0),
            a.hash.as_str(),
        );
        let kb = (
            b.family,
            b.members.first().map(|m| m.path.as_str()).unwrap_or(""),
            b.members.first().map(|m| m.line).unwrap_or(0),
            b.hash.as_str(),
        );
        ka.cmp(&kb)
    });
    groups
}

/// DUP001 findings: one finding per verified group.
pub fn rule_dup001(side: &SideAnalysis) -> Vec<Finding> {
    let mut findings = Vec::new();
    for g in clone_groups(side) {
        let n = g.members.len();
        let locations: Vec<String> = g
            .members
            .iter()
            .map(|m| format!("{}:{}:{}", m.path, m.line, m.column))
            .collect();
        let evidence = vec![
            EvidenceItem::new("structural match", format!("{n} functions share the same canonical token sequence (hash {}, {n} verified members); behavior may differ: this is a structural match, not proof of identical behavior", &g.hash[..g.hash.len().min(12)])),
            EvidenceItem::new("tokens", format!("{} significant body tokens (minimum {}); bound names, formatting and comments are normalized away", g.tokens, side.settings.min_clone_tokens)),
            EvidenceItem::new("language-family", g.family.to_string()),
            EvidenceItem::new("members", locations.join(", ")),
            EvidenceItem::new("group-key", format!("{}:{}", g.family, blake3::hash(g.canonical.as_bytes()))),
        ];
        let mut evidence = evidence;
        let mut locations = g.members.iter().map(|m| {
            // Keep symbol metadata aligned with the ordered member locations.
            evidence.push(EvidenceItem::new("symbol", m.name.clone()));
            Location {
                path: m.path.clone(),
                side: Side::Current,
                line: m.line,
                column: m.column,
            }
        });
        let Some(location) = locations.next() else {
            continue;
        };
        let related_locations = locations.collect();
        findings.push(Finding {
            id: String::new(),
            rule_id: RuleIds::DUP001.to_string(),
            category: Category::Duplicates,
            severity: Level::Medium,
            confidence: Level::High,
            status: Status::Current,
            message: format!("{n} functions share a structural match: {}",g.members.iter().map(|m|format!("`{}` ({})",m.name,m.path)).collect::<Vec<_>>().join(", ")),
            location, related_locations, evidence,
            suggestion: "Compare inputs, edge cases and error handling before sharing an implementation. Behavior may differ.".into(),
        });
    }
    findings
}
