//! Shareable result cards (SVG and PNG) rendered locally with bundled fonts.
//!
//! Cards contain aggregate metrics only: no source text, no file paths, no
//! absolute paths and no usernames. A project name is shown only when the
//! caller passes it explicitly.

use crate::badge::escape_xml as esc;
use crate::health::HealthStatus;
use crate::model::*;
use crate::roast::RoastLanguage;
use crate::text::is_bidi_control;
use resvg::usvg;
use std::sync::OnceLock;

const FONT_VAZIR_REGULAR: &[u8] = include_bytes!("assets/fonts/Vazirmatn-Regular.ttf");
const FONT_VAZIR_BOLD: &[u8] = include_bytes!("assets/fonts/Vazirmatn-Bold.ttf");
const FONT_MONO_REGULAR: &[u8] = include_bytes!("assets/fonts/JetBrainsMono-Regular.ttf");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardTheme {
    Light,
    Dark,
}

impl CardTheme {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" | "cream" => Some(CardTheme::Light),
            "dark" | "chocolate" => Some(CardTheme::Dark),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CardTheme::Light => "light",
            CardTheme::Dark => "dark",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardSize {
    Social,
    Square,
}

impl CardSize {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "social" | "1200x630" | "1200×630" | "wide" => Some(CardSize::Social),
            "square" | "1080x1080" | "1080×1080" => Some(CardSize::Square),
            _ => None,
        }
    }

    pub fn dimensions(self) -> (u32, u32) {
        match self {
            CardSize::Social => (1200, 630),
            CardSize::Square => (1080, 1080),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CardSize::Social => "social",
            CardSize::Square => "square",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CardOptions {
    pub theme: CardTheme,
    pub size: CardSize,
    pub language: RoastLanguage,
    /// Shown on the card only when explicitly provided (privacy default: none).
    pub project_name: Option<String>,
    /// Roast message to include (only when the caller enabled roast mode).
    pub roast: Option<String>,
}

impl Default for CardOptions {
    fn default() -> Self {
        CardOptions {
            theme: CardTheme::Light,
            size: CardSize::Social,
            language: RoastLanguage::En,
            project_name: None,
            roast: None,
        }
    }
}

struct Palette {
    bg: &'static str,
    panel: &'static str,
    border: &'static str,
    ink: &'static str,
    muted: &'static str,
    track: &'static str,
    accent: &'static str,
    good: &'static str,
    logo_box: &'static str,
    logo_mark: &'static str,
    plate_fill: &'static str,
    plate_text: &'static str,
}

fn palette(theme: CardTheme) -> Palette {
    match theme {
        CardTheme::Light => Palette {
            bg: "#FFF8EF",
            panel: "#FFFFFF",
            border: "#F0E2D2",
            ink: "#241B16",
            muted: "#6F625A",
            track: "#F1E3D3",
            accent: "#FF7A21",
            good: "#15803D",
            logo_box: "#241B16",
            logo_mark: "#FF7A21",
            plate_fill: "#241B16",
            plate_text: "#FF7A21",
        },
        CardTheme::Dark => Palette {
            bg: "#241B16",
            panel: "#2F251F",
            border: "#3D312A",
            ink: "#FFF8EF",
            muted: "#D6CCC3",
            track: "#3D312A",
            accent: "#FF7A21",
            good: "#4ADE80",
            logo_box: "#FF7A21",
            logo_mark: "#241B16",
            plate_fill: "#FF7A21",
            plate_text: "#241B16",
        },
    }
}

fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(T[(b0 >> 2) as usize] as char);
        out.push(T[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(b2 & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn font_css() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(|| {
        format!(
            "<style>@font-face{{font-family:'Vazirmatn';font-weight:400;src:url(data:font/ttf;base64,{}) format('truetype');}}@font-face{{font-family:'Vazirmatn';font-weight:700;src:url(data:font/ttf;base64,{}) format('truetype');}}@font-face{{font-family:'JetBrains Mono';font-weight:400;src:url(data:font/ttf;base64,{}) format('truetype');}}</style>",
            base64_encode(FONT_VAZIR_REGULAR),
            base64_encode(FONT_VAZIR_BOLD),
            base64_encode(FONT_MONO_REGULAR),
        )
    })
}

fn latin_width_factor(c: char) -> f32 {
    if c == ' ' {
        return 0.29;
    }
    if "ilI.,:'/!".contains(c) {
        return 0.33;
    }
    if "mwMW".contains(c) {
        return 0.86;
    }
    if c.is_ascii_digit() {
        return 0.58;
    }
    if c.is_ascii_uppercase() {
        return 0.68;
    }
    0.56
}

fn char_width_factor(c: char, mono: bool) -> f32 {
    if mono {
        return 0.6;
    }
    if c.is_ascii() {
        return latin_width_factor(c);
    }
    if ('\u{0600}'..='\u{06FF}').contains(&c) {
        0.5
    } else {
        0.56
    }
}

/// Estimate rendered text width for layout spacing (not used for clipping).
fn est_width(s: &str, size: f32, mono: bool) -> f32 {
    s.chars()
        .filter(|c| !is_bidi_control(*c) && !c.is_control())
        .map(|c| size * char_width_factor(c, mono))
        .sum()
}

fn has_persian(s: &str) -> bool {
    s.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

/// Wrap RTL text in an explicit right-to-left embedding so trailing
/// punctuation and mixed numbers keep their Persian reading order.
fn bidi_text(s: &str) -> String {
    if has_persian(s) {
        format!("\u{202B}{s}\u{202C}")
    } else {
        s.to_string()
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c.is_control() || is_bidi_control(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        collapsed
    } else {
        let mut out: String = collapsed
            .chars()
            .take(max_chars.saturating_sub(1))
            .collect();
        out.push('…');
        out
    }
}

fn truncate_to_width(s: &str, size: f32, max_width: f32) -> String {
    if est_width(s, size, false) <= max_width {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while chars.len() > 1
        && est_width(
            &format!("{}…", chars.iter().collect::<String>()),
            size,
            false,
        ) > max_width
    {
        chars.pop();
    }
    format!("{}…", chars.into_iter().collect::<String>().trim_end())
}

fn join_word(head: &str, word: &str) -> String {
    if head.is_empty() {
        word.to_string()
    } else {
        format!("{head} {word}")
    }
}

fn push_wrapped_overflow(
    mut lines: Vec<String>,
    words: &[&str],
    mut i: usize,
    size: f32,
    max_width: f32,
) -> Vec<String> {
    let mut last = lines.pop().unwrap_or_default();
    while i < words.len() {
        let cand = join_word(&last, words[i]);
        if est_width(&cand, size, false) > max_width {
            break;
        }
        last = cand;
        i += 1;
    }
    while last.chars().count() > 1 && est_width(&format!("{last}…"), size, false) > max_width {
        last.pop();
    }
    lines.push(format!("{}…", last.trim_end()));
    lines
}

fn wrap_text(text: &str, size: f32, max_width: f32, max_lines: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return vec![];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut i = 0usize;
    while i < words.len() {
        let cand = join_word(&cur, words[i]);
        if est_width(&cand, size, false) <= max_width || cur.is_empty() {
            cur = cand;
            i += 1;
            continue;
        }
        lines.push(std::mem::take(&mut cur));
        if lines.len() == max_lines {
            return push_wrapped_overflow(lines, &words, i, size, max_width);
        }
    }
    if !cur.is_empty() && lines.len() < max_lines {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[allow(clippy::too_many_arguments)]
fn text_el(
    x: f32,
    y: f32,
    size: f32,
    weight: u32,
    fill: &str,
    anchor: &str,
    mono: bool,
    content: &str,
) -> String {
    let family = if mono {
        "JetBrains Mono, monospace"
    } else {
        "Vazirmatn, sans-serif"
    };
    let anchor_attr = match anchor {
        "middle" => " text-anchor=\"middle\"",
        "end" => " text-anchor=\"end\"",
        _ => "",
    };
    let body = esc(&bidi_text(content));
    format!(
        "<text x=\"{x:.1}\" y=\"{y:.1}\" font-family=\"{family}\" font-size=\"{size}\" font-weight=\"{weight}\" fill=\"{fill}\"{anchor_attr}>{body}</text>"
    )
}

fn grade_word_fa(grade: &str) -> &'static str {
    match grade {
        "A+" => "عالی",
        "A" => "خیلی خوب",
        "B" => "خوب",
        "C" => "نیاز به بهبود",
        "D" => "ضعیف",
        "F" => "بحرانی",
        _ => "دادهٔ ناکافی",
    }
}

fn grade_word_en(grade: &str) -> &'static str {
    match grade {
        "A+" => "Excellent",
        "A" => "Great",
        "B" => "Good",
        "C" => "Needs improvement",
        "D" => "Poor",
        "F" => "Critical",
        _ => "Insufficient data",
    }
}

struct CatInfo {
    label: String,
    count: u32,
    score: Option<u32>,
}

struct CardModel<'a> {
    report: &'a Report,
    opts: &'a CardOptions,
    pal: Palette,
    fa: bool,
    health: Option<&'a crate::health::HealthReport>,
    insufficient: bool,
    provisional: bool,
    score: Option<u32>,
    grade: Option<String>,
    grade_word: String,
    cats: Vec<CatInfo>,
    files_analyzed: u64,
    project_name: Option<String>,
    roast: Option<String>,
}

impl<'a> CardModel<'a> {
    fn new(report: &'a Report, opts: &'a CardOptions) -> Self {
        let fa = opts.language == RoastLanguage::Fa;
        let health = report.health.as_ref();
        let insufficient = match health {
            Some(h) => h.status == HealthStatus::Insufficient,
            None => true,
        };
        let provisional = health.map(|h| h.provisional).unwrap_or(false);
        let score = if insufficient {
            None
        } else {
            health.and_then(|h| h.score)
        };
        let grade = if insufficient {
            None
        } else {
            health.and_then(|h| h.grade.map(|g| g.as_str().to_string()))
        };
        let grade_word = match &grade {
            Some(g) => {
                if fa {
                    grade_word_fa(g).to_string()
                } else {
                    grade_word_en(g).to_string()
                }
            }
            None => {
                if fa {
                    "دادهٔ ناکافی".to_string()
                } else {
                    "Insufficient data".to_string()
                }
            }
        };
        let cat_score = |cat: Category| -> Option<u32> {
            match health.and_then(|h| h.categories.iter().find(|c| c.category == cat)) {
                Some(hc) if hc.applicable && !insufficient => hc.score,
                _ => None,
            }
        };
        let mk = |label_en: &str, label_fa: &str, cat: Category, count: u32| -> CatInfo {
            CatInfo {
                label: if fa { label_fa } else { label_en }.to_string(),
                count,
                score: cat_score(cat),
            }
        };
        let count_rules = crate::badge::count_findings;
        let dead = count_rules(report, &[RuleIds::DEAD001, RuleIds::DEAD002]);
        let duplicates = count_rules(report, &[RuleIds::DUP001]);
        let complexity = count_rules(report, &[RuleIds::CPLX001]);
        let deps = count_rules(report, &[RuleIds::DEP001, RuleIds::DEP002]);
        let cats = vec![
            mk("Dead code", "کد مرده", Category::Dead, dead),
            mk("Duplicates", "کد تکراری", Category::Duplicates, duplicates),
            mk("Complexity", "پیچیدگی", Category::Complexity, complexity),
            mk("Dependencies", "وابستگی‌ها", Category::Deps, deps),
        ];
        let files_analyzed = health
            .map(|h| h.inputs.source_files)
            .unwrap_or(report.coverage.analyzed as u64);
        let project_name = opts
            .project_name
            .as_deref()
            .map(|s| truncate_chars(s, 36))
            .filter(|s| !s.is_empty());
        let roast = opts
            .roast
            .as_deref()
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|s| !s.is_empty());
        CardModel {
            report,
            opts,
            pal: palette(opts.theme),
            fa,
            health,
            insufficient,
            provisional,
            score,
            grade,
            grade_word,
            cats,
            files_analyzed,
            project_name,
            roast,
        }
    }

    fn l(&self, en: &'static str, fa: &'static str) -> &'static str {
        if self.fa {
            fa
        } else {
            en
        }
    }

    fn svg_title(&self) -> String {
        match (self.score, &self.grade) {
            (Some(s), Some(g)) => format!("VibeLint health card: {s}/100 (grade {g})"),
            _ => "VibeLint health card: insufficient data".to_string(),
        }
    }

    fn svg_desc(&self) -> String {
        let mut parts = vec![format!(
            "Dead code: {}, duplicate groups: {}, complexity: {}, dependency issues: {}; {} files analyzed.",
            self.cats[0].count,
            self.cats[1].count,
            self.cats[2].count,
            self.cats[3].count,
            self.files_analyzed
        )];
        if let Some(p) = &self.project_name {
            parts.push(format!("Project: {p}."));
        }
        if let Some(h) = self.health {
            parts.push(format!("Algorithm health-v{}.", h.algorithm_version));
            if self.insufficient {
                parts.push(h.notes.join(" "));
            }
        }
        parts.join(" ")
    }
}

fn total_findings(m: &CardModel) -> u32 {
    m.report
        .findings
        .iter()
        .filter(|f| !matches!(f.status, Status::Resolved | Status::Unknown))
        .count() as u32
}

fn header(m: &CardModel, margin: f32, top: f32) -> String {
    let width = m.opts.size.dimensions().0 as f32;
    let (box_x, text_x, anchor) = if m.fa {
        (width - margin - 44.0, width - margin - 60.0, "end")
    } else {
        (margin, margin + 60.0, "start")
    };
    let mut s = String::new();
    s.push_str(&format!(
        "<rect x=\"{box_x:.1}\" y=\"{top:.1}\" width=\"44\" height=\"44\" rx=\"13\" fill=\"{}\"/>",
        m.pal.logo_box
    ));
    s.push_str(&format!(
        "<path d=\"M2 5l7 14L16 5M14 19l7-14\" transform=\"translate({:.2}, {:.2}) scale(1.05)\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
        box_x + 8.9,
        top + 9.4,
        m.pal.logo_mark
    ));
    s.push_str(&text_el(
        text_x,
        top + 25.0,
        30.0,
        700,
        m.pal.ink,
        anchor,
        false,
        "VibeLint",
    ));
    s.push_str(&text_el(
        text_x,
        top + 46.0,
        13.0,
        400,
        m.pal.muted,
        anchor,
        true,
        "health-v1.0",
    ));
    s
}

fn ring(
    cx: f32,
    cy: f32,
    r: f32,
    stroke: f32,
    frac: Option<f32>,
    insufficient: bool,
    pal: &Palette,
) -> String {
    let circ = 2.0 * std::f32::consts::PI * r;
    let mut s = format!(
        r#"<circle cx="{cx}" cy="{cy}" r="{}" fill="none" stroke="{}" stroke-opacity=".64" stroke-width="7" stroke-dasharray="1.6 {}"/>"#,
        r + 18.,
        pal.muted,
        2. * std::f32::consts::PI * (r + 18.) / 60. - 1.6
    );
    if insufficient {
        s.push_str(&format!(
            "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.1}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{stroke:.1}\" stroke-dasharray=\"6 9\" stroke-linecap=\"round\"/>",
            pal.track
        ));
        return s;
    }
    s.push_str(&format!(
        "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.1}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{stroke:.1}\"/>",
        pal.track
    ));
    if let Some(f) = frac {
        if f >= 0.999 {
            s.push_str(&format!(
                "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.1}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{stroke:.1}\"/>",
                pal.accent
            ));
        } else if f > 0.002 {
            let dash = circ * f.clamp(0.0, 1.0);
            s.push_str(&format!(
                "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.1}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{stroke:.1}\" stroke-linecap=\"round\" stroke-dasharray=\"{dash:.2} {circ:.2}\" transform=\"rotate(-90 {cx:.1} {cy:.1})\"/>",
                pal.accent
            ));
        }
    }
    s
}

/// Compose the score number, `/100`, grade plate and grade word for the
/// horizontal score row. Returns (svg, plate_center_x, plate_bottom).
fn score_row(
    m: &CardModel,
    main_x: f32,
    baseline: f32,
    big_size: f32,
    plate: f32,
) -> (String, f32, f32) {
    let pal = &m.pal;
    let num = match m.score {
        Some(s) => s.to_string(),
        None => "n/a".to_string(),
    };
    let num_size = if m.score.is_some() {
        big_size
    } else {
        big_size * 0.62
    };
    let num_w = est_width(&num, num_size, false).max(num_size * 0.5);
    let unit = "/100";
    let unit_size = (big_size * 0.22).max(26.0);
    let unit_w = est_width(unit, unit_size, false);
    let gap1 = big_size * 0.07;
    let gap2 = big_size * 0.15;
    let mut s = String::new();
    let (anchor, unit_x, plate_x) = if m.fa {
        let unit_right = main_x - num_w - gap1;
        ("end", unit_right, unit_right - unit_w - gap2 - plate)
    } else {
        let unit_left = main_x + num_w + gap1;
        ("start", unit_left, unit_left + unit_w + gap2)
    };
    let num_color = if m.score.is_some() {
        pal.ink
    } else {
        pal.muted
    };
    s.push_str(&text_el(
        main_x, baseline, num_size, 700, num_color, anchor, false, &num,
    ));
    s.push_str(&text_el(
        unit_x, baseline, unit_size, 400, pal.muted, anchor, false, unit,
    ));
    let plate_y = baseline - plate + 4.0;
    s.push_str(&format!(
        "<rect x=\"{plate_x:.1}\" y=\"{plate_y:.1}\" width=\"{plate:.1}\" height=\"{plate:.1}\" rx=\"{:.1}\" fill=\"{}\"/>",
        plate * 0.24,
        pal.plate_fill
    ));
    let grade_text = m.grade.clone().unwrap_or_else(|| "n/a".to_string());
    let grade_size = if grade_text.len() <= 2 {
        plate * 0.5
    } else {
        plate * 0.34
    };
    s.push_str(&text_el(
        plate_x + plate / 2.0,
        plate_y + plate * 0.5 + grade_size * 0.36,
        grade_size,
        700,
        pal.plate_text,
        "middle",
        false,
        &grade_text,
    ));
    let mut word = m.grade_word.clone();
    if m.provisional && !m.insufficient {
        word.push_str(m.l(" · provisional", " · موقت"));
    }
    let word_color = if m.insufficient {
        pal.muted
    } else {
        pal.accent
    };
    s.push_str(&text_el(
        plate_x + plate / 2.0,
        plate_y + plate + 26.0,
        16.0,
        700,
        word_color,
        "middle",
        false,
        &word,
    ));
    (s, plate_x + plate / 2.0, plate_y + plate)
}

fn footer(m: &CardModel, width: f32, margin: f32, y: f32) -> String {
    let pal = &m.pal;
    let mut s = String::new();
    let url = "github.com/zyron-orion/VibeLint";
    let files_text = if m.fa {
        format!("{} فایل تحلیل‌شده", m.files_analyzed)
    } else {
        format!(
            "{} {} analyzed",
            m.files_analyzed,
            if m.files_analyzed == 1 {
                "file"
            } else {
                "files"
            }
        )
    };
    let files_size = 14.0;
    if m.fa {
        s.push_str(&text_el(
            width - margin,
            y,
            14.0,
            400,
            pal.muted,
            "end",
            true,
            url,
        ));
        let left = margin;
        s.push_str(&text_el(
            left,
            y,
            files_size,
            400,
            pal.muted,
            "start",
            false,
            &files_text,
        ));
        if let Some(name) = &m.project_name {
            let files_w = est_width(&files_text, files_size, false);
            let max_name_w = (width - 2.0 * margin - files_w - 16.0).max(120.0);
            let name = truncate_to_width(name, files_size, max_name_w);
            let name_x = left + files_w + 14.0;
            s.push_str(&text_el(
                name_x, y, files_size, 700, pal.ink, "start", false, &name,
            ));
        }
    } else {
        s.push_str(&text_el(
            margin, y, 14.0, 400, pal.muted, "start", true, url,
        ));
        let right = width - margin;
        s.push_str(&text_el(
            right,
            y,
            files_size,
            400,
            pal.muted,
            "end",
            false,
            &files_text,
        ));
        if let Some(name) = &m.project_name {
            let files_w = est_width(&files_text, files_size, false);
            let max_name_w = (width - 2.0 * margin - files_w - 16.0).max(120.0);
            let name = truncate_to_width(name, files_size, max_name_w);
            let name_x = right - files_w - 14.0;
            s.push_str(&text_el(
                name_x, y, files_size, 700, pal.ink, "end", false, &name,
            ));
        }
    }
    s
}

fn roast_panel(
    m: &CardModel,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    text_size: f32,
    line_height: f32,
) -> String {
    let Some(roast) = &m.roast else {
        return String::new();
    };
    let pal = &m.pal;
    let mut s = String::new();
    s.push_str(&format!(
        "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"20\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
        pal.panel, pal.border
    ));
    let max_w = w - 56.0;
    let lines = wrap_text(roast, text_size, max_w, 3);
    let block_h = lines.len() as f32 * line_height;
    let first_baseline = y + (h - block_h) / 2.0 + text_size * 0.82;
    let (tx, anchor) = if m.fa {
        (x + w - 28.0, "end")
    } else {
        (x + 28.0, "start")
    };
    for (i, line) in lines.iter().enumerate() {
        s.push_str(&text_el(
            tx,
            first_baseline + i as f32 * line_height,
            text_size,
            400,
            pal.ink,
            anchor,
            false,
            line,
        ));
    }
    s
}

fn category_bar(m: &CardModel, x: f32, y: f32, w: f32, h: f32, info: &CatInfo) -> String {
    let pal = &m.pal;
    let mut s = format!(
        "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"{:.1}\" fill=\"{}\"/>",
        h / 2.0,
        pal.track
    );
    if m.insufficient {
        return s;
    }
    if let Some(score) = info.score {
        let fill_w = (w * score as f32 / 100.0).max(if score > 0 { h } else { 0.0 });
        if fill_w > 0.0 {
            s.push_str(&format!(
                "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{fill_w:.1}\" height=\"{h:.1}\" rx=\"{:.1}\" fill=\"{}\"/>",
                h / 2.0,
                pal.accent
            ));
        }
    }
    s
}

fn meta_text(m: &CardModel, max_width: f32, size: f32) -> String {
    if m.insufficient {
        let reason = m
            .health
            .and_then(|hh| hh.notes.first().cloned())
            .unwrap_or_else(|| {
                m.l(
                    "Not enough analyzable data for a score.",
                    "دادهٔ کافی برای امتیازدهی وجود ندارد.",
                )
                .to_string()
            });
        return truncate_to_width(&reason, size, max_width);
    }
    let total = total_findings(m);
    if m.fa {
        format!("{total} یافته در این گزارش")
    } else {
        format!(
            "{total} {} in this report",
            if total == 1 { "finding" } else { "findings" }
        )
    }
}

fn cat_dot_color(m: &CardModel, count: u32) -> &'static str {
    if m.insufficient {
        m.pal.muted
    } else if count > 0 {
        m.pal.accent
    } else {
        m.pal.good
    }
}

fn under_ring_text(m: &CardModel) -> String {
    if m.insufficient {
        m.l("Insufficient data", "دادهٔ ناکافی").to_string()
    } else if m.provisional {
        m.l("provisional score", "نمرهٔ موقت").to_string()
    } else {
        m.l("out of 100", "از ۱۰۰").to_string()
    }
}

fn under_ring_color(m: &CardModel) -> &'static str {
    if m.insufficient || m.provisional {
        m.pal.accent
    } else {
        m.pal.muted
    }
}

fn ring_center(s: &mut String, m: &CardModel, cx: f32, cy: f32, score_size: f32, na_size: f32) {
    match m.score {
        Some(sc) => s.push_str(&text_el(
            cx,
            cy + 16.0,
            score_size,
            700,
            m.pal.ink,
            "middle",
            false,
            &sc.to_string(),
        )),
        None => s.push_str(&text_el(
            cx,
            cy + 12.0,
            na_size,
            700,
            m.pal.muted,
            "middle",
            false,
            "n/a",
        )),
    }
}

#[allow(clippy::too_many_arguments)]
fn category_value(
    s: &mut String,
    m: &CardModel,
    info: &CatInfo,
    x: f32,
    y: f32,
    count_size: f32,
    cap_size: f32,
    cap_dy: f32,
    anchor: &str,
) {
    match info.score {
        Some(score) if !m.insufficient => {
            s.push_str(&text_el(
                x,
                y,
                count_size,
                700,
                m.pal.ink,
                anchor,
                false,
                &info.count.to_string(),
            ));
            let cap = format!("{} {score}/100", m.l("score", "امتیاز"));
            s.push_str(&text_el(
                x,
                y + cap_dy,
                cap_size,
                400,
                m.pal.muted,
                anchor,
                false,
                &cap,
            ));
        }
        _ => {
            s.push_str(&text_el(
                x,
                y,
                count_size,
                700,
                m.pal.muted,
                anchor,
                false,
                "–",
            ));
            s.push_str(&text_el(
                x,
                y + cap_dy,
                cap_size,
                400,
                m.pal.muted,
                anchor,
                false,
                m.l("not scored", "ارزیابی نشد"),
            ));
        }
    }
}

fn social_cat_row(m: &CardModel, panel_x: f32, ry: f32, info: &CatInfo) -> String {
    let pal = &m.pal;
    let panel_w = 438.0f32;
    let (dot_cx, label_x, lx_anchor) = if m.fa {
        (panel_x + panel_w - 31.0, panel_x + panel_w - 44.0, "end")
    } else {
        (panel_x + 31.0, panel_x + 44.0, "start")
    };
    let mut s = format!(
        "<circle cx=\"{dot_cx:.1}\" cy=\"{:.1}\" r=\"4.5\" fill=\"{}\"/>",
        ry + 13.0,
        cat_dot_color(m, info.count)
    );
    s.push_str(&text_el(
        label_x,
        ry + 19.0,
        18.0,
        400,
        pal.ink,
        lx_anchor,
        false,
        &info.label,
    ));
    let track_x = if m.fa {
        panel_x + panel_w - 28.0 - 190.0
    } else {
        panel_x + 28.0
    };
    s.push_str(&category_bar(m, track_x, ry + 29.0, 190.0, 5.0, info));
    let count_x = if m.fa {
        panel_x + 28.0
    } else {
        panel_x + panel_w - 28.0
    };
    let count_anchor = if m.fa { "start" } else { "end" };
    category_value(
        &mut s,
        m,
        info,
        count_x,
        ry + 22.0,
        24.0,
        11.0,
        16.0,
        count_anchor,
    );
    s
}

fn social_panel(m: &CardModel, panel_x: f32, panel_y: f32) -> String {
    let pal = &m.pal;
    let panel_w = 438.0f32;
    let panel_h = 502.0f32;
    let mut s = format!(
        "<rect x=\"{panel_x:.1}\" y=\"{panel_y:.1}\" width=\"{panel_w:.1}\" height=\"{panel_h:.1}\" rx=\"28\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
        pal.panel, pal.border
    );
    let cx = panel_x + panel_w / 2.0;
    let cy = panel_y + 132.0;
    let frac = m.score.map(|sc| sc as f32 / 100.0);
    s.push_str(&ring(cx, cy, 78.0, 13.0, frac, m.insufficient, pal));
    ring_center(&mut s, m, cx, cy, 48.0, 34.0);
    s.push_str(&text_el(
        cx,
        cy + 87.0 + 30.0,
        15.0,
        700,
        under_ring_color(m),
        "middle",
        false,
        &under_ring_text(m),
    ));
    for (i, info) in m.cats.iter().enumerate() {
        let ry = panel_y + 292.0 + i as f32 * 48.0;
        s.push_str(&social_cat_row(m, panel_x, ry, info));
    }
    s
}

fn build_social(m: &CardModel) -> String {
    let pal = &m.pal;
    let w = 1200.0f32;
    let margin = 72.0f32;
    let main_x = if m.fa { w - margin } else { margin };
    let box_x = if m.fa { main_x - 580.0 } else { main_x };
    let panel_x = if m.fa { margin } else { w - margin - 438.0 };
    let anchor = if m.fa { "end" } else { "start" };
    let mut s = String::new();
    s.push_str(&header(m, margin, 44.0));
    s.push_str(&text_el(
        main_x,
        172.0,
        18.0,
        400,
        pal.muted,
        anchor,
        false,
        m.l("Project health score", "امتیاز سلامت پروژه"),
    ));
    let (row, _pcx, pbottom) = score_row(m, main_x, 318.0, 150.0, 84.0);
    s.push_str(&row);
    s.push_str(&text_el(
        main_x,
        pbottom + 52.0,
        15.0,
        400,
        pal.muted,
        anchor,
        false,
        &meta_text(m, 580.0, 15.0),
    ));
    s.push_str(&roast_panel(m, box_x, 394.0, 580.0, 118.0, 21.0, 30.0));
    s.push_str(&footer(m, w, margin, 596.0));
    s.push_str(&social_panel(m, panel_x, 64.0));
    s
}

fn square_ring_block(m: &CardModel) -> String {
    let pal = &m.pal;
    let w = 1080.0f32;
    let margin = 72.0f32;
    let ring_cx = if m.fa {
        margin + 100.0
    } else {
        w - margin - 100.0
    };
    let ring_cy = 306.0f32;
    let frac = m.score.map(|sc| sc as f32 / 100.0);
    let mut s = String::new();
    s.push_str(&ring(
        ring_cx,
        ring_cy,
        82.0,
        13.0,
        frac,
        m.insufficient,
        pal,
    ));
    ring_center(&mut s, m, ring_cx, ring_cy, 46.0, 32.0);
    s.push_str(&text_el(
        ring_cx,
        ring_cy + 82.0 + 32.0,
        15.0,
        700,
        under_ring_color(m),
        "middle",
        false,
        &under_ring_text(m),
    ));
    s
}

fn square_cell(
    m: &CardModel,
    cell_x: f32,
    cell_y: f32,
    cell_w: f32,
    cell_h: f32,
    info: &CatInfo,
) -> String {
    let pal = &m.pal;
    let mut s = format!(
        "<rect x=\"{cell_x:.1}\" y=\"{cell_y:.1}\" width=\"{cell_w:.1}\" height=\"{cell_h:.1}\" rx=\"24\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
        pal.panel, pal.border
    );
    let (label_x, l_anchor, count_x, c_anchor) = if m.fa {
        (cell_x + cell_w - 28.0, "end", cell_x + 28.0, "start")
    } else {
        (cell_x + 28.0, "start", cell_x + cell_w - 28.0, "end")
    };
    let dot_cx = if m.fa {
        cell_x + cell_w - 33.0
    } else {
        cell_x + 32.0
    };
    let label_shift = if m.fa { -12.0 } else { 12.0 };
    s.push_str(&format!(
        "<circle cx=\"{dot_cx:.1}\" cy=\"{:.1}\" r=\"5\" fill=\"{}\"/>",
        cell_y + 36.0,
        cat_dot_color(m, info.count)
    ));
    s.push_str(&text_el(
        label_x + label_shift,
        cell_y + 43.0,
        21.0,
        400,
        pal.ink,
        l_anchor,
        false,
        &info.label,
    ));
    category_value(
        &mut s,
        m,
        info,
        count_x,
        cell_y + 58.0,
        42.0,
        13.0,
        22.0,
        c_anchor,
    );
    s.push_str(&category_bar(
        m,
        cell_x + 28.0,
        cell_y + cell_h - 34.0,
        cell_w - 56.0,
        6.0,
        info,
    ));
    s
}

fn square_cells(m: &CardModel, margin: f32, grid_top: f32, cell_h: f32, gap_y: f32) -> String {
    let w = 1080.0f32;
    let gap_x = 24.0f32;
    let cell_w = (w - 2.0 * margin - gap_x) / 2.0;
    let mut s = String::new();
    for (i, info) in m.cats.iter().enumerate() {
        let col = (i % 2) as f32;
        let row_i = (i / 2) as f32;
        let cell_x = if m.fa {
            w - margin - cell_w - col * (cell_w + gap_x)
        } else {
            margin + col * (cell_w + gap_x)
        };
        let cell_y = grid_top + row_i * (cell_h + gap_y);
        s.push_str(&square_cell(m, cell_x, cell_y, cell_w, cell_h, info));
    }
    s
}

fn build_square(m: &CardModel) -> String {
    let pal = &m.pal;
    let w = 1080.0f32;
    let margin = 72.0f32;
    let main_x = if m.fa { w - margin } else { margin };
    let anchor = if m.fa { "end" } else { "start" };
    let mut s = String::new();
    s.push_str(&header(m, margin, 64.0));
    s.push_str(&text_el(
        main_x,
        214.0,
        19.0,
        400,
        pal.muted,
        anchor,
        false,
        m.l("Project health score", "امتیاز سلامت پروژه"),
    ));
    let (row, _pcx, pbottom) = score_row(m, main_x, 396.0, 170.0, 96.0);
    s.push_str(&row);
    s.push_str(&square_ring_block(m));
    s.push_str(&text_el(
        main_x,
        (pbottom + 64.0).max(486.0),
        16.0,
        400,
        pal.muted,
        anchor,
        false,
        &meta_text(m, w - 2.0 * margin, 16.0),
    ));
    let has_roast = m.roast.is_some();
    let (grid_top, cell_h, gap_y, footer_y) = if has_roast {
        s.push_str(&roast_panel(
            m,
            margin,
            508.0,
            w - 2.0 * margin,
            132.0,
            22.0,
            31.0,
        ));
        (664.0, 150.0, 22.0, 1032.0)
    } else {
        (530.0, 178.0, 28.0, 1008.0)
    };
    s.push_str(&square_cells(m, margin, grid_top, cell_h, gap_y));
    s.push_str(&footer(m, w, margin, footer_y));
    s
}

// The contour lines sit behind the score panel and mirror with the layout.
fn contours(fa: bool, width: u32, height: u32) -> String {
    let flip = if fa { -1 } else { 1 };
    let offset = if fa { width } else { 0 };
    let mut out = format!(
        r##"<g transform="translate({offset} 0) scale({flip} 1)"><svg width="{width}" height="{height}" viewBox="0 0 1200 630" preserveAspectRatio="none" fill="none" stroke="#FF7926">"##
    );
    for i in 0..48 {
        let x = 400 + i * 14;
        let y = 376 - i * 8;
        let a = 818 + i * 9;
        let b = 300 + i * 5;
        let c = 525 + i * 9;
        let d = 910 - i * 4;
        let end = 380 + i * 3;
        let opacity = (0.12 + i as f32 * 0.014) * if width == height { 0.28 } else { 1. };
        out.push_str(&format!(r#"<path d="M{x} -12 C{a} {y} {b} 260 {c} 364 S{d} 345 1240 {end}" stroke-opacity="{opacity:.3}" stroke-width="2"/>"#));
    }
    out.push_str("</svg></g>");
    out
}

fn build_svg(report: &Report, opts: &CardOptions, embed_fonts: bool) -> String {
    let m = CardModel::new(report, opts);
    let (w, h) = opts.size.dimensions();
    let mut body = String::new();
    if embed_fonts {
        body.push_str(font_css());
    }
    body.push_str(&format!(
        "<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/>",
        m.pal.bg
    ));
    body.push_str(&contours(m.fa, w, h));
    match opts.size {
        CardSize::Social => body.push_str(&build_social(&m)),
        CardSize::Square => body.push_str(&build_square(&m)),
    }
    let title = esc(&m.svg_title());
    let desc = esc(&m.svg_desc());
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"{title}\"><title>{title}</title><desc>{desc}</desc>{body}</svg>\n"
    )
}

/// Render a standalone SVG card with bundled fonts embedded as data URIs.
pub fn render_svg(report: &Report, opts: &CardOptions) -> String {
    build_svg(report, opts, true)
}

/// Render a PNG card locally with resvg using the bundled fonts only (no
/// system fonts, no network).
pub fn render_png(report: &Report, opts: &CardOptions) -> Result<Vec<u8>, String> {
    let svg = build_svg(report, opts, false);
    let (w, h) = opts.size.dimensions();
    let resolver = usvg::FontdbResolver::new(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(FONT_VAZIR_REGULAR.to_vec());
        db.load_font_data(FONT_VAZIR_BOLD.to_vec());
        db.load_font_data(FONT_MONO_REGULAR.to_vec());
        db
    });
    let resolvers = usvg::Resolvers {
        font: &resolver,
        ..Default::default()
    };
    let options = usvg::Options {
        font_family: "Vazirmatn".to_string(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_data(svg.as_bytes(), &options, &resolvers)
        .map_err(|e| format!("card SVG could not be parsed: {e}"))?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| "card pixmap could not be allocated".to_string())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );
    let mut out: Vec<u8> = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| format!("PNG encoder failed: {e}"))?;
        writer
            .write_image_data(pixmap.data())
            .map_err(|e| format!("PNG data could not be written: {e}"))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::{score_health, HealthMetrics};

    const PNG_SIG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

    fn clean_report() -> Report {
        let findings = vec![];
        let cov = Coverage {
            analyzed: 12,
            ..Default::default()
        };
        let health = score_health(
            &HealthMetrics {
                source_files: 12,
                logical_lines: 240,
                functions: 24,
                clone_eligible_functions: 15,
                cycle_capable_modules: 12,
                measurable_dependencies: 3,
                ..Default::default()
            },
            &cov,
            &findings,
            None,
            0,
        );
        Report {
            schema_version: "1.0".into(),
            tool_version: "0.3.0".into(),
            mode: Mode::Scan,
            base_revision: None,
            coverage: cov,
            summary: Summary::default(),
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

    fn empty_report() -> Report {
        let cov = Coverage::default();
        let health = score_health(&HealthMetrics::default(), &cov, &[], None, 0);
        Report {
            schema_version: "1.0".into(),
            tool_version: "0.3.0".into(),
            mode: Mode::Scan,
            base_revision: None,
            coverage: cov,
            summary: Summary::default(),
            findings: vec![],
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

    fn png_dims(bytes: &[u8]) -> (u32, u32) {
        assert_eq!(&bytes[..8], PNG_SIG, "PNG signature");
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        (w, h)
    }

    #[test]
    fn png_has_valid_signature_and_dimensions() {
        for (size, dims) in [
            (CardSize::Social, (1200u32, 630u32)),
            (CardSize::Square, (1080, 1080)),
        ] {
            let opts = CardOptions {
                size,
                ..Default::default()
            };
            let bytes = render_png(&clean_report(), &opts).expect("png renders");
            assert_eq!(png_dims(&bytes), dims);
            assert!(
                bytes.len() > 10_000,
                "PNG should contain real rendered content"
            );
        }
    }

    #[test]
    fn svg_is_valid_root_with_required_content_and_fonts() {
        let opts = CardOptions::default();
        let svg = render_svg(&clean_report(), &opts);
        assert!(svg.contains("<?xml version=\"1.0\""));
        assert!(svg.contains("xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.contains("width=\"1200\" height=\"630\""));
        assert!(svg.contains("VibeLint"));
        assert!(svg.contains("github.com/zyron-orion/VibeLint"));
        assert!(svg.contains("health-v1.0"));
        assert!(svg.contains("font-face"));
        assert!(svg.contains("data:font/ttf;base64,"));
        assert!(svg.contains("A+"));
        assert!(!svg.contains("<script"));
        assert!(!svg.contains("href=\"http"));
    }

    #[test]
    fn privacy_default_omits_project_name_and_paths() {
        let svg = render_svg(&clean_report(), &CardOptions::default());
        assert!(!svg.contains("src/"));
        assert!(!svg.to_lowercase().contains("users"));
        let named = render_svg(
            &clean_report(),
            &CardOptions {
                project_name: Some("  My <Secret> \"Project\"  ".to_string()),
                ..Default::default()
            },
        );
        assert!(named.contains("My &lt;Secret&gt; &quot;Project&quot;"));
    }

    #[test]
    fn long_project_names_are_truncated_and_escaped() {
        let hostile = CardOptions {
            project_name: Some("Proj <b> & \"friends\"".to_string()),
            ..Default::default()
        };
        let svg = render_svg(&clean_report(), &hostile);
        assert!(!svg.contains("<b>"));
        assert!(svg.contains("Proj &lt;b&gt; &amp; &quot;friends&quot;"));

        let long =
            "a very long project name that would otherwise overflow the footer area completely";
        let opts = CardOptions {
            project_name: Some(long.to_string()),
            ..Default::default()
        };
        let svg = render_svg(&clean_report(), &opts);
        assert!(svg.contains("…"));
        assert!(!svg.contains(long));
    }

    #[test]
    fn persian_card_is_rtl_with_persian_text_and_persian_roast() {
        let opts = CardOptions {
            language: RoastLanguage::Fa,
            roast: Some("این همه تابع بلااستفاده داری، داری موزهٔ کد راه می‌ندازی؟".to_string()),
            ..Default::default()
        };
        let svg = render_svg(&clean_report(), &opts);
        assert!(svg.contains("امتیاز سلامت پروژه"));
        assert!(svg.contains("کد مرده"));
        assert!(svg.contains("موزهٔ کد"));
        assert!(
            svg.contains('\u{202B}'),
            "RTL embedding used for Persian text"
        );
    }

    #[test]
    fn insufficient_data_card_does_not_show_zero_scores() {
        let opts = CardOptions::default();
        let svg = render_svg(&empty_report(), &opts);
        assert!(svg.contains("Insufficient data"));
        assert!(svg.contains(">n/a<"));
        assert!(!svg.contains("100/100"));
        let bytes = render_png(&empty_report(), &opts).expect("insufficient card renders");
        assert_eq!(png_dims(&bytes), (1200, 630));
    }

    #[test]
    fn themes_and_languages_produce_different_output() {
        let light = render_svg(&clean_report(), &CardOptions::default());
        let dark = render_svg(
            &clean_report(),
            &CardOptions {
                theme: CardTheme::Dark,
                ..Default::default()
            },
        );
        assert_ne!(light, dark);
        assert!(dark.contains("#241B16"));
        let fa = render_svg(
            &clean_report(),
            &CardOptions {
                language: RoastLanguage::Fa,
                ..Default::default()
            },
        );
        assert_ne!(light, fa);
        let sq = render_svg(
            &clean_report(),
            &CardOptions {
                size: CardSize::Square,
                ..Default::default()
            },
        );
        assert!(sq.contains("width=\"1080\" height=\"1080\""));
    }

    #[test]
    fn cards_are_deterministic() {
        let opts = CardOptions::default();
        assert_eq!(
            render_svg(&clean_report(), &opts),
            render_svg(&clean_report(), &opts)
        );
        assert_eq!(
            render_png(&clean_report(), &opts).unwrap(),
            render_png(&clean_report(), &opts).unwrap()
        );
    }
}
