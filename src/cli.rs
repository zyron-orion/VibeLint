//! Command-line interface and command execution.
//!
//! Exit codes (precedence 2 > 3 > 1 > 0):
//! * 0 — completed, no configured threshold reached;
//! * 1 — completed, at least one eligible finding met `--fail-on`;
//! * 2 — invalid arguments or config, missing base, fatal error;
//! * 3 — partial analysis, usable report emitted with coverage warnings.

use crate::config::{resolve_inside, validate_relative_path, RunOptions, Settings};
use crate::model::*;
use crate::pipeline::meets_threshold;
use crate::render::{self, Style};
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
    after_help = "Examples:\n  vibelint scan .\n  vibelint scan . --format json --fail-on medium\n  vibelint scan . --format html -o report.html\n  vibelint diff . --base HEAD --format markdown\n  vibelint diff . --format prompt -o review.txt\n  vibelint mcp --stdio --root /absolute/path/to/project\n\nMCP server:\n  --stdio                              serve MCP JSON-RPC over stdin/stdout (only transport)\n  --root DIR                           fixed trusted root; every tool call is confined to it\n\nShared options:\n  --format text|compact|json|markdown|prompt|html   report format (default text)\n  -o, --output FILE                    write the report to FILE\n  --no-color                           disable ANSI color (NO_COLOR is honored)\n  --threads N                          parsing worker threads (1-256)\n  --config FILE                        configuration file instead of vibelint.toml\n  --only LIST                          comma-separated: dead,duplicates,complexity,deps\n  --fail-on LEVEL                      off|low|medium|high (default off)\n  diff also accepts --base REV         base commit (default HEAD)\n\nExit codes: 0 completed, 1 threshold met, 2 invalid usage/config or missing base,\n3 partial analysis (report still written). Precedence: 2, then 3, then 1, then 0."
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

fn common_setup(path: &Path, common: &CommonArgs) -> Result<(Option<Vec<Category>>, PathBuf), i32> {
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
    match output {
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(content.as_bytes())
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
                blake3::hash(content.as_bytes())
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
                f.write_all(content.as_bytes())?;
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

/// Collect `.gitignore` and `.ignore` files from the worktree root down to the
/// scan directory (these apply to files inside the scan directory).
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

fn run_scan(args: ScanArgs) -> i32 {
    let (only_cats, root) = match common_setup(&args.path, &args.common) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let settings = match settings_for(&root, &args.common) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let only = only_cats.as_deref();
    let format = args.common.format;

    // Discover first so the output path can be checked against the inputs
    // before any output is produced.
    let plan = crate::api::plan_scan(&root, &settings);
    let protected = plan.inputs();
    if let Err(code) = check_output(&root, &args.common.output, &protected) {
        return code;
    }
    let n_files = plan.file_count();
    progress(format, &format!("vibelint: analyzing {n_files} file(s)..."));
    let report = crate::api::finish_scan(
        plan,
        settings,
        only,
        args.common.threads.map(|t| t as usize),
    );
    let style = Style {
        color: color_enabled(&args.common, format),
    };
    let rendered = render::render(&report, format_name(format), style);
    if let Err(code) = write_output(&root, &args.common.output, &rendered) {
        return code;
    }
    progress(format, "vibelint: done");
    exit_code(&report, args.common.fail_on)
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

fn run_diff(args: DiffArgs) -> i32 {
    let (only_cats, root) = match common_setup(&args.path, &args.common) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let settings = match settings_for(&root, &args.common) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let only = only_cats.as_deref();
    let format = args.common.format;

    let plan = match crate::api::plan_diff(&root, &args.base, &settings) {
        Ok(p) => p,
        Err(e) => return usage_error(&e.message(), e.hint()),
    };
    let protected = plan.inputs();
    if let Err(code) = check_output(&root, &args.common.output, &protected) {
        return code;
    }
    let short_commit = &plan.base_commit[..plan.base_commit.len().min(12)];
    progress(
        format,
        &format!(
            "vibelint: comparing base {} ({} file(s)) with working tree ({} file(s))...",
            short_commit,
            plan.base_file_count(),
            plan.current_file_count()
        ),
    );
    let report = crate::api::finish_diff(
        plan,
        &args.base,
        settings,
        only,
        args.common.threads.map(|t| t as usize),
    );
    let style = Style {
        color: color_enabled(&args.common, format),
    };
    let rendered = render::render(&report, format_name(format), style);
    if let Err(code) = write_output(&root, &args.common.output, &rendered) {
        return code;
    }
    progress(format, "vibelint: done");
    exit_code(&report, args.common.fail_on)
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
