//! Command-line interface and command execution.
//!
//! Exit codes (precedence 2 > 3 > 1 > 0):
//! * 0 — completed, no configured threshold reached;
//! * 1 — completed, at least one eligible finding met `--fail-on`;
//! * 2 — invalid arguments or config, missing base, fatal error;
//! * 3 — partial analysis, usable report emitted with coverage warnings.

use crate::badge::{render_badge, BadgeKind};
use crate::card::{render_png, render_svg, CardOptions, CardSize, CardTheme};
use crate::config::{resolve_inside, validate_relative_path, RunOptions, Settings};
use crate::model::*;
use crate::pipeline::meets_threshold;
use crate::render::{self, Style};
use crate::roast::RoastLanguage;
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::collections::BTreeSet;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

pub const EXIT_OK: i32 = 0;
pub const EXIT_FINDINGS: i32 = 1;
pub const EXIT_ERROR: i32 = 2;
pub const EXIT_PARTIAL: i32 = 3;

#[derive(Debug, Parser)]
#[command(
    name = "vibelint",
    version,
    about = "Offline reviewer for codebases after a coding session: dead code candidates, structural duplicates, complexity, dependency cycles and unused packages, with Git comparison.",
    after_help = "Examples:\n  vibelint scan .\n  vibelint scan . --format json --fail-on medium\n  vibelint scan . --format html -o report.html\n  vibelint scan . --roast --lang fa\n  vibelint scan . --card report.png --card-theme dark --card-size social\n  vibelint scan . --badge health.svg --badge grade=grade.svg\n  vibelint diff . --base HEAD --format markdown\n  vibelint diff . --format prompt -o review.txt\n  vibelint mcp --stdio --root /absolute/path/to/project\n\nMCP server:\n  --stdio                              serve MCP JSON-RPC over stdin/stdout (only transport)\n  --root DIR                           fixed trusted root; every tool call is confined to it\n\nShared options:\n  --format text|compact|json|markdown|prompt|html   report format (default text)\n  -o, --output FILE                    write the report to FILE\n  --no-color                           disable ANSI color (NO_COLOR is honored)\n  --threads N                          parsing worker threads (1-256)\n  --config FILE                        configuration file instead of vibelint.toml\n  --only LIST                          comma-separated: dead,duplicates,complexity,deps\n  --fail-on LEVEL                      off|low|medium|high (default off)\n  --roast                              add an offline Roast My Code message\n  --ai                                 preview and confirm optional online review (aggregate counts by default)
  --ai-confirm                         consent to send without a prompt; requires --ai
  --ai-mode summary|findings|context   review level: counts only, sanitized findings, or one finding with snippet
  --ai-finding ID                      active finding ID for --ai-mode context
  --ai-goal explain|fix|prompt         context review goal (default explain)
  --lang en|fa                         language for --ai, --roast and --card (default en)\n  --roast-seed N                       seed for reproducible roast variation (default 0)\n  --card FILE                          also write a PNG or SVG share card (by extension)\n  --card-theme light|dark              card theme (default light)\n  --card-size social|square            card dimensions: 1200x630 or 1080x1080 (default social)\n  --project-name NAME                  optional project name on the card (omitted by default)\n  --badge [KIND=]FILE                  also write an SVG badge (health, grade, dead, duplicates, complexity, deps)\n  diff also accepts --base REV         base commit (default HEAD)\n\nExit codes: 0 completed, 1 threshold met, 2 invalid usage/config or missing base,\n3 partial analysis (report still written). Precedence: 2, then 3, then 1, then 0."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Analyze the current working tree (works outside Git).
    Scan(ScanArgs),
    /// Compare the working tree with a base Git revision.
    Diff(DiffArgs),
    /// Run a local read-only Model Context Protocol server over stdio.
    Mcp(McpArgs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Text,
    /// One line per finding, with location and severity.
    Compact,
    Json,
    Markdown,
    Prompt,
    /// Self-contained offline HTML report (prefer `-o report.html`).
    Html,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FailOn {
    Off,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Lang {
    En,
    Fa,
}

impl Lang {
    fn roast(self) -> RoastLanguage {
        match self {
            Lang::En => RoastLanguage::En,
            Lang::Fa => RoastLanguage::Fa,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CardThemeArg {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CardSizeArg {
    /// 1200 x 630 for social previews.
    Social,
    /// 1080 x 1080 for square posts.
    Square,
}

impl CardSizeArg {
    fn size(self) -> CardSize {
        match self {
            CardSizeArg::Social => CardSize::Social,
            CardSizeArg::Square => CardSize::Square,
        }
    }
}

impl CardThemeArg {
    fn theme(self) -> CardTheme {
        match self {
            CardThemeArg::Light => CardTheme::Light,
            CardThemeArg::Dark => CardTheme::Dark,
        }
    }
}

impl FailOn {
    fn level(self) -> Level {
        match self {
            FailOn::Off => Level::Low,
            FailOn::Low => Level::Low,
            FailOn::Medium => Level::Medium,
            FailOn::High => Level::High,
        }
    }
    fn is_off(self) -> bool {
        self == FailOn::Off
    }
}

#[derive(Debug, Args)]
pub struct CommonArgs {
    /// Output format: text, compact, json, markdown, prompt or html.
    #[arg(long, value_enum, default_value = "text")]
    pub format: Format,
    /// Write the report to FILE instead of stdout (must not overwrite an existing path or a scanned input).
    #[arg(short = 'o', long = "output", value_name = "FILE")]
    pub output: Option<PathBuf>,
    /// Disable ANSI color in the text format (NO_COLOR is also honored).
    #[arg(long)]
    pub no_color: bool,
    /// Number of worker threads used for parsing (bounded).
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u16).range(1..=256))]
    pub threads: Option<u16>,
    /// Use FILE as the configuration instead of <PATH>/vibelint.toml.
    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,
    /// Comma-separated category filter: dead,duplicates,complexity,deps.
    #[arg(long, value_name = "LIST")]
    pub only: Option<String>,
    /// Exit 1 when a visible finding meets this severity (diff mode: introduced findings only).
    #[arg(long, value_enum, default_value = "off")]
    pub fail_on: FailOn,
    /// Add an offline "Roast My Code" line (deterministic; never mocks incomplete or empty scans).
    #[arg(long)]
    pub roast: bool,
    /// Preview aggregate rule counts and ask before sending to VibeLint AI.
    #[arg(long)]
    pub ai: bool,
    /// Consent to send prepared AI data without an interactive prompt. Requires --ai.
    #[arg(long, requires = "ai")]
    pub ai_confirm: bool,
    /// AI review level: summary (counts only), findings (sanitized) or context (one finding with snippet).
    #[arg(long, value_enum, requires = "ai")]
    pub ai_mode: Option<crate::ai::ReviewMode>,
    /// Active finding ID for --ai-mode context.
    #[arg(long, value_name = "ID", requires = "ai")]
    pub ai_finding: Option<String>,
    /// Goal for --ai-mode context: explain, fix or prompt.
    #[arg(long, value_enum, requires = "ai")]
    pub ai_goal: Option<crate::ai::ReviewGoal>,
    /// Language for --ai, --roast and --card: en or fa (default en).
    #[arg(long, value_enum, default_value = "en")]
    pub lang: Lang,
    /// Seed for reproducible roast variation (default 0).
    #[arg(long, value_name = "N")]
    pub roast_seed: Option<u64>,
    /// Also write a shareable result card; the extension selects PNG or SVG.
    #[arg(long, value_name = "FILE")]
    pub card: Option<PathBuf>,
    /// Card theme: light (warm cream) or dark (deep chocolate).
    #[arg(long, value_enum, default_value = "light")]
    pub card_theme: CardThemeArg,
    /// Card dimensions: social (1200x630) or square (1080x1080).
    #[arg(long, value_enum, default_value = "social")]
    pub card_size: CardSizeArg,
    /// Optional project name shown on the card (omitted by default for privacy).
    #[arg(long, value_name = "NAME")]
    pub project_name: Option<String>,
    /// Also write an SVG badge ([KIND=]FILE; KIND: health, grade, dead, duplicates, complexity, deps).
    #[arg(long, value_name = "[KIND=]FILE", action = clap::ArgAction::Append)]
    pub badge: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ScanArgs {
    /// Directory to analyze (default: current directory).
    #[arg(default_value = ".")]
    pub path: PathBuf,
    #[command(flatten)]
    pub common: CommonArgs,
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    /// Directory to compare (default: current directory). Must be inside a Git worktree.
    #[arg(default_value = ".")]
    pub path: PathBuf,
    /// Base revision to compare against (default: HEAD).
    #[arg(long, default_value = "HEAD")]
    pub base: String,
    #[command(flatten)]
    pub common: CommonArgs,
}

#[derive(Debug, Args)]
pub struct McpArgs {
    /// Serve the Model Context Protocol over stdin/stdout (the only supported transport).
    #[arg(long)]
    pub stdio: bool,
    /// Absolute path of the trusted project root. Every tool call is confined to it.
    #[arg(long, value_name = "DIR")]
    pub root: PathBuf,
}

/// Parsed `--only` filter.
pub fn parse_only(raw: &str) -> Result<Vec<Category>, String> {
    let mut out = Vec::new();
    if raw.trim().is_empty() {
        return Err(
            "--only needs at least one category: dead, duplicates, complexity or deps".to_string(),
        );
    }
    for part in raw.split(',') {
        let p = part.trim();
        if p.is_empty() {
            return Err(format!(
                "--only has an empty category in `{raw}`; use dead,duplicates,complexity,deps"
            ));
        }
        match Category::parse(p) {
            Some(c) => {
                if !out.contains(&c) {
                    out.push(c);
                }
            }
            None => return Err(format!("unsupported --only category `{p}`; valid categories are dead, duplicates, complexity and deps")),
        }
    }
    Ok(out)
}

fn usage_error(msg: &str, hint: &str) -> i32 {
    eprintln!("error: {msg}\nhint: {hint}");
    EXIT_ERROR
}

/// Entry point used by `main`: returns the process exit code.
pub fn run(cli: Cli) -> i32 {
    let Some(command) = cli.command else {
        eprintln!("error: a subcommand is required\nhint: run `vibelint scan [PATH]` or `vibelint diff [PATH] [--base REV]`; see `vibelint --help`");
        return EXIT_ERROR;
    };
    match command {
        Command::Scan(args) => run_scan(args),
        Command::Diff(args) => run_diff(args),
        Command::Mcp(args) => run_mcp(args),
    }
}

fn run_mcp(args: McpArgs) -> i32 {
    if !args.stdio {
        return usage_error(
            "the MCP server only supports the stdio transport",
            "run `vibelint mcp --stdio --root /absolute/path/to/project`",
        );
    }
    if !args.root.is_absolute() {
        return usage_error(
            &format!("--root `{}` must be an absolute path", args.root.display()),
            "pass an absolute project directory, for example --root /home/me/project or --root C:\\work\\project",
        );
    }
    let root = match std::fs::canonicalize(&args.root) {
        Ok(r) => r,
        Err(e) => {
            return usage_error(
                &format!("--root `{}` cannot be read: {e}", args.root.display()),
                "pass an existing project directory",
            )
        }
    };
    match std::fs::metadata(&root) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => {
            return usage_error(
                &format!("--root `{}` is not a directory", args.root.display()),
                "pass the project directory that contains the code",
            )
        }
        Err(e) => {
            return usage_error(
                &format!("--root `{}` cannot be read: {e}", args.root.display()),
                "pass an existing project directory",
            )
        }
    }
    match crate::mcp::run_stdio(root) {
        Ok(()) => EXIT_OK,
        Err(e) => {
            eprintln!("error: MCP server failed: {e}");
            EXIT_ERROR
        }
    }
}

fn validate_ai_args(common: &CommonArgs) -> Result<(), i32> {
    let context = common.ai_mode == Some(crate::ai::ReviewMode::Context);
    if context && common.ai_finding.is_none() {
        return Err(usage_error(
            "`--ai-mode context` requires `--ai-finding ID`",
            "example: vibelint scan . --ai --ai-mode context --ai-finding <id>",
        ));
    }
    if !context && common.ai_finding.is_some() {
        return Err(usage_error(
            "`--ai-finding` is only valid with `--ai-mode context`",
            "add --ai-mode context or omit --ai-finding",
        ));
    }
    if !context && common.ai_goal.is_some() {
        return Err(usage_error(
            "`--ai-goal` is only valid with `--ai-mode context`",
            "add --ai-mode context or omit --ai-goal",
        ));
    }
    Ok(())
}

fn common_setup(path: &Path, common: &CommonArgs) -> Result<(Option<Vec<Category>>, PathBuf), i32> {
    validate_ai_args(common)?;
    // `--only` filters output only; all prerequisite analysis always runs.
    let only = match &common.only {
        Some(raw) => {
            Some(parse_only(raw).map_err(|e| usage_error(&e, "example: --only dead,duplicates"))?)
        }
        None => None,
    };
    let root = std::fs::canonicalize(path).map_err(|e| {
        usage_error(
            &format!("path `{}` cannot be read: {e}", path.display()),
            "pass an existing directory",
        )
    })?;
    let meta = std::fs::metadata(&root).map_err(|e| {
        usage_error(
            &format!("path `{}` cannot be read: {e}", root.display()),
            "pass an existing directory",
        )
    })?;
    if !meta.is_dir() {
        return Err(usage_error(
            &format!("path `{}` is not a directory", path.display()),
            "pass the directory that contains the project",
        ));
    }
    Ok((only, root))
}

fn check_output(
    root: &Path,
    output: &Option<PathBuf>,
    protected: &BTreeSet<String>,
) -> Result<(), i32> {
    let Some(out) = output else { return Ok(()) };
    // Destination must be inside the scan root (relative paths resolve against
    // the current directory like other CLI paths, so canonicalize the parent).
    let abs = if out.is_absolute() {
        out.clone()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(out)
    };
    let parent = abs.parent().unwrap_or_else(|| Path::new("."));
    let Some(name) = abs.file_name() else {
        return Err(usage_error(
            "--output needs a file name",
            "example: -o review.json",
        ));
    };
    let parent_canon = std::fs::canonicalize(parent).map_err(|_| {
        usage_error(
            &format!("output directory `{}` does not exist", parent.display()),
            "create the directory or choose another output path",
        )
    })?;
    let dest = parent_canon.join(name);
    if !dest.starts_with(root) {
        return Err(usage_error(
            &format!(
                "output path `{}` is outside the scanned directory `{}`",
                dest.display(),
                root.display()
            ),
            "write the report inside the scanned directory or to stdout",
        ));
    }
    if let Ok(meta) = std::fs::symlink_metadata(&dest) {
        if meta.file_type().is_symlink() {
            return Err(usage_error(
                &format!(
                    "output path `{}` is a symbolic link; refusing to write through it",
                    dest.display()
                ),
                "choose a new, regular output file",
            ));
        }
        if meta.is_file() {
            return Err(usage_error(
                &format!(
                    "output path `{}` already exists; refusing to overwrite it",
                    dest.display()
                ),
                "choose a new output file name or remove the existing file yourself",
            ));
        }
        return Err(usage_error(
            &format!(
                "output path `{}` exists and is not a regular file",
                dest.display()
            ),
            "choose a new output file name",
        ));
    }
    if let Ok(rel) = dest.strip_prefix(root) {
        let rel_s = rel.to_string_lossy().replace('\\', "/");
        if let Err(e) = validate_relative_path(&rel_s) {
            return Err(usage_error(
                &format!("output path is not a valid project path: {e}"),
                "choose a path inside the scanned directory",
            ));
        }
        if protected.contains(&rel_s) {
            return Err(usage_error(&format!("output path `{}` is one of the analyzed input files; refusing to overwrite an input", rel_s), "choose a new output file name"));
        }
    }
    Ok(())
}

fn write_output(root: &Path, output: &Option<PathBuf>, content: &str) -> Result<(), i32> {
    write_bytes(root, output, content.as_bytes())
}

fn write_bytes(root: &Path, output: &Option<PathBuf>, content: &[u8]) -> Result<(), i32> {
    match output {
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(content)
                .and_then(|_| stdout.flush())
                .map_err(|e| {
                    usage_error(
                        &format!("stdout could not be written: {e}"),
                        "check whether the output pipe is closed or write to a file with -o",
                    )
                })?;
            Ok(())
        }
        Some(out) => {
            let abs = if out.is_absolute() {
                out.clone()
            } else {
                std::env::current_dir()
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join(out)
            };
            let parent = abs.parent().unwrap_or_else(|| Path::new("."));
            let name = abs.file_name().ok_or_else(|| {
                usage_error("--output needs a file name", "example: -o review.md")
            })?;
            let parent_canon = std::fs::canonicalize(parent).map_err(|e| {
                usage_error(
                    &format!(
                        "output directory `{}` does not exist: {e}",
                        parent.display()
                    ),
                    "create the directory first",
                )
            })?;
            let dest = parent_canon.join(name);
            let _ = root;
            // Atomic: write a unique temporary file in the same directory, then
            // link/rename into place without replacing an existing path.
            let tmp = parent_canon.join(format!(
                ".vibelint-{}-{}.tmp",
                std::process::id(),
                blake3::hash(content)
                    .to_hex()
                    .as_str()
                    .chars()
                    .take(8)
                    .collect::<String>()
            ));
            let write_res = (|| -> std::io::Result<()> {
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&tmp)?;
                f.write_all(content)?;
                f.sync_all()?;
                Ok(())
            })();
            if let Err(e) = write_res {
                let _ = std::fs::remove_file(&tmp);
                return Err(usage_error(
                    &format!("report could not be written to `{}`: {e}", dest.display()),
                    "check directory permissions and free space",
                ));
            }
            // `hard_link` fails if the destination exists, which closes the
            // race with a concurrent creation; remove the temp afterwards.
            let link_res = std::fs::hard_link(&tmp, &dest);
            let _ = std::fs::remove_file(&tmp);
            match link_res {
                Ok(()) => Ok(()),
                Err(e) => {
                    if e.kind() == std::io::ErrorKind::AlreadyExists {
                        Err(usage_error(
                            &format!(
                                "output path `{}` already exists; refusing to overwrite it",
                                dest.display()
                            ),
                            "choose a new output file name",
                        ))
                    } else if std::fs::symlink_metadata(&dest)
                        .map(|m| m.file_type().is_symlink())
                        .unwrap_or(false)
                    {
                        Err(usage_error(
                            &format!(
                                "output path `{}` is a symbolic link; refusing to write through it",
                                dest.display()
                            ),
                            "choose a new, regular output file",
                        ))
                    } else {
                        Err(usage_error(
                            &format!("report could not be written to `{}`: {e}", dest.display()),
                            "check directory permissions and free space",
                        ))
                    }
                }
            }
        }
    }
}

fn parse_badges(raw: &[String]) -> Result<Vec<(BadgeKind, PathBuf)>, i32> {
    let mut out = Vec::new();
    for item in raw {
        let (kind, file) = match item.split_once('=') {
            Some((k, f)) => {
                let kind = BadgeKind::parse(k).ok_or_else(|| {
                    usage_error(
                        &format!("unsupported badge kind `{k}`"),
                        "use health, grade, dead, duplicates, complexity or deps, for example --badge grade=grade.svg",
                    )
                })?;
                (kind, f.to_string())
            }
            None => (BadgeKind::Health, item.clone()),
        };
        if file.trim().is_empty() {
            return Err(usage_error(
                "--badge needs a file name",
                "example: --badge health.svg or --badge grade=grade.svg",
            ));
        }
        out.push((kind, PathBuf::from(file)));
    }
    Ok(out)
}

fn card_format(path: &Path) -> Result<&'static str, i32> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => Ok("png"),
        "svg" => Ok("svg"),
        _ => Err(usage_error(
            &format!(
                "--card path `{}` must end with .png or .svg",
                path.display()
            ),
            "example: --card report.png or --card report.svg",
        )),
    }
}

fn build_extras(
    report: &Report,
    common: &CommonArgs,
    card: &Option<PathBuf>,
    badges: &[(BadgeKind, PathBuf)],
) -> Result<Vec<(PathBuf, Vec<u8>)>, i32> {
    let mut out = Vec::new();
    if let Some(card_path) = card {
        let fmt = card_format(card_path)?;
        let opts = CardOptions {
            theme: common.card_theme.theme(),
            size: common.card_size.size(),
            language: common.lang.roast(),
            project_name: common.project_name.clone(),
            roast: report.roast.as_ref().map(|r| r.message.clone()),
        };
        let bytes = match fmt {
            "png" => render_png(report, &opts).map_err(|e| {
                usage_error(
                    &format!("card could not be rendered: {e}"),
                    "choose a .png or .svg destination inside the scanned directory",
                )
            })?,
            _ => render_svg(report, &opts).into_bytes(),
        };
        out.push((card_path.clone(), bytes));
    }
    for (kind, path) in badges {
        out.push((path.clone(), render_badge(report, *kind).into_bytes()));
    }
    Ok(out)
}

fn progress_enabled(format: Format) -> bool {
    format == Format::Text
        && std::io::stderr().is_terminal()
        && std::env::var_os("NO_PROGRESS").is_none()
}

fn progress(format: Format, msg: &str) {
    if progress_enabled(format) {
        eprintln!("{msg}");
    }
}

fn settings_for(root: &Path, common: &CommonArgs) -> Result<Settings, i32> {
    Settings::load(root, common.config.as_deref()).map_err(|e| {
        usage_error(
            &e.0,
            "fix the configuration file or omit --config to use defaults",
        )
    })
}

fn color_enabled(common: &CommonArgs, format: Format) -> bool {
    matches!(format, Format::Text | Format::Compact)
        && common.output.is_none()
        && !common.no_color
        && std::env::var_os("NO_COLOR").is_none()
        && std::io::stdout().is_terminal()
}

fn exit_code(report: &Report, fail_on: FailOn) -> i32 {
    let partial = report.coverage.failed > 0 || report.summary.unknown > 0;
    let findings_gate = if fail_on.is_off() {
        false
    } else {
        let threshold = fail_on.level();
        let eligible = report.findings.iter().filter(|f| {
            if report.mode == Mode::Diff {
                f.status == Status::Introduced
            } else {
                f.status != Status::Resolved
            }
        });
        eligible
            .into_iter()
            .any(|f| meets_threshold(f.severity, threshold))
    };
    // Precedence: 2 (handled earlier) > 3 > 1 > 0.
    if partial {
        EXIT_PARTIAL
    } else if findings_gate {
        EXIT_FINDINGS
    } else {
        EXIT_OK
    }
}

fn parse_common_extras(common: &CommonArgs) -> Result<Vec<(BadgeKind, PathBuf)>, i32> {
    let badges = parse_badges(&common.badge)?;
    if let Some(card) = &common.card {
        card_format(card)?;
    }
    Ok(badges)
}

fn check_extras(
    root: &Path,
    common: &CommonArgs,
    badges: &[(BadgeKind, PathBuf)],
    protected: &BTreeSet<String>,
) -> Result<(), i32> {
    if let Some(card) = &common.card {
        check_output(root, &Some(card.clone()), protected)?;
    }
    for (_, path) in badges {
        check_output(root, &Some(path.clone()), protected)?;
    }
    Ok(())
}

fn apply_roast(report: &mut Report, common: &CommonArgs) {
    if common.roast {
        let seed = common.roast_seed.unwrap_or(0);
        report.roast = Some(crate::roast::generate(report, common.lang.roast(), seed));
    }
}

fn emit_report(
    root: &Path,
    common: &CommonArgs,
    mut report: Report,
    badges: &[(BadgeKind, PathBuf)],
    format: Format,
) -> i32 {
    apply_roast(&mut report, common);
    let extras = match build_extras(&report, common, &common.card, badges) {
        Ok(e) => e,
        Err(code) => return code,
    };
    let style = Style {
        color: color_enabled(common, format),
    };
    let mut rendered = render::render(&report, format_name(format), style);
    if common.ai {
        let mode = common.ai_mode.unwrap_or(crate::ai::ReviewMode::Summary);
        let goal = common.ai_goal.unwrap_or(crate::ai::ReviewGoal::Explain);
        if let Some(text) = crate::ai::review(
            &report,
            root,
            mode,
            goal,
            common.ai_finding.as_deref(),
            common.lang == Lang::Fa,
            common.ai_confirm,
        ) {
            match format {
                Format::Text | Format::Compact => {
                    rendered.push_str(&format!("\nVibeLint AI\n{text}\n"));
                }
                Format::Html => {
                    let safe = crate::html::escape_html(&text);
                    let review = format!(
                        r#"<body><aside class="aiAnswer" dir="auto"><b>VibeLint AI</b>
{safe}</aside>"#
                    );
                    rendered = rendered.replacen("<body>", &review, 1);
                }
                _ => eprintln!("VibeLint AI\n{text}"),
            }
        }
    }
    if let Err(code) = write_output(root, &common.output, &rendered) {
        return code;
    }
    for (path, bytes) in extras {
        if let Err(code) = write_bytes(root, &Some(path), &bytes) {
            return code;
        }
    }
    progress(format, "vibelint: done");
    exit_code(&report, common.fail_on)
}

fn run_scan(args: ScanArgs) -> i32 {
    let (only_cats, root) = match common_setup(&args.path, &args.common) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let settings = match settings_for(&root, &args.common) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let badges = match parse_common_extras(&args.common) {
        Ok(b) => b,
        Err(code) => return code,
    };
    let format = args.common.format;

    // Discover first so output paths can be checked against the inputs before
    // any output is produced.
    let plan = crate::api::plan_scan(&root, &settings);
    let protected = plan.inputs();
    if let Err(code) = check_output(&root, &args.common.output, &protected) {
        return code;
    }
    if let Err(code) = check_extras(&root, &args.common, &badges, &protected) {
        return code;
    }
    let n_files = plan.file_count();
    progress(format, &format!("vibelint: analyzing {n_files} file(s)..."));
    let report = crate::api::finish_scan(
        plan,
        settings,
        only_cats.as_deref(),
        args.common.threads.map(|t| t as usize),
    );
    emit_report(&root, &args.common, report, &badges, format)
}

fn format_name(f: Format) -> &'static str {
    match f {
        Format::Text => "text",
        Format::Compact => "compact",
        Format::Json => "json",
        Format::Markdown => "markdown",
        Format::Prompt => "prompt",
        Format::Html => "html",
    }
}

fn load_diff_plan(
    root: &Path,
    base: &str,
    settings: &Settings,
) -> Result<crate::api::DiffPlan, i32> {
    crate::api::plan_diff(root, base, settings).map_err(|e| usage_error(&e.message(), e.hint()))
}

fn log_diff_progress(format: Format, plan: &crate::api::DiffPlan) {
    let short_commit = &plan.base_commit[..plan.base_commit.len().min(12)];
    let message = format!(
        "vibelint: comparing base {} ({} file(s)) with working tree ({} file(s))...",
        short_commit,
        plan.base_file_count(),
        plan.current_file_count()
    );
    progress(format, &message);
}

struct DiffSetup {
    only_cats: Option<Vec<Category>>,
    root: PathBuf,
    settings: Settings,
    badges: Vec<(BadgeKind, PathBuf)>,
}

fn diff_setup(path: &Path, common: &CommonArgs) -> Result<DiffSetup, i32> {
    let (only_cats, root) = common_setup(path, common)?;
    let settings = settings_for(&root, common)?;
    let badges = parse_common_extras(common)?;
    Ok(DiffSetup {
        only_cats,
        root,
        settings,
        badges,
    })
}

fn prepare_diff(
    args: &DiffArgs,
    root: &Path,
    settings: &Settings,
    badges: &[(BadgeKind, PathBuf)],
) -> Result<crate::api::DiffPlan, i32> {
    let plan = load_diff_plan(root, &args.base, settings)?;
    let protected = plan.inputs();
    check_output(root, &args.common.output, &protected)?;
    check_extras(root, &args.common, badges, &protected)?;
    log_diff_progress(args.common.format, &plan);
    Ok(plan)
}

fn run_diff(args: DiffArgs) -> i32 {
    let setup = match diff_setup(&args.path, &args.common) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let plan = match prepare_diff(&args, &setup.root, &setup.settings, &setup.badges) {
        Ok(p) => p,
        Err(code) => return code,
    };
    let report = crate::api::finish_diff(
        plan,
        &args.base,
        setup.settings,
        setup.only_cats.as_deref(),
        args.common.threads.map(|t| t as usize),
    );
    emit_report(
        &setup.root,
        &args.common,
        report,
        &setup.badges,
        args.common.format,
    )
}

/// Resolve a relative project path under the root for tests.
pub fn resolve_project_path(root: &Path, rel: &str) -> Result<PathBuf, String> {
    resolve_inside(root, rel)
}

/// Run options helper retained for library users.
pub fn options_from_common(common: &CommonArgs) -> RunOptions {
    RunOptions {
        settings: Settings::default(),
        threads: common.threads.map(|t| t as usize),
        only: None,
        fail_on: common.fail_on.level(),
    }
}
