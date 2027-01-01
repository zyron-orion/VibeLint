//! Pre-share security check for a folder or supported archive.
//!
//! The check looks for credentials, private keys, environment and credential
//! files, and files that usually should not be shared (dependency folders,
//! build output, caches, logs and version control metadata). It never prints
//! or stores a matched secret value, follows no symbolic links, and runs
//! completely offline.

use crate::archive::ArchiveSkip;
use crate::html::escape_html;
use crate::render::{escape_markdown, escape_terminal, markdown_code};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Cursor, Read};
use std::path::Path;
use std::sync::OnceLock;

pub const SHARE_SCHEMA_VERSION: &str = "1.0";

const MAX_FINDINGS: usize = 400;
const MAX_FILE_SCAN_BYTES: u64 = 64 * 1024 * 1024;
const MAX_LINE_BYTES: usize = 1024 * 1024;
const OVERLAP_BYTES: usize = 4096;
const BINARY_PROBE_BYTES: usize = 8192;
const MAX_ARCHIVE_SKIP_FINDINGS: usize = 100;

fn default_line() -> Option<u32> {
    None
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShareFinding {
    /// Stable rule identifier, for example `secret.github_token`.
    pub rule: String,
    /// secret, env_file, key_file, credential_file, extra or warning.
    pub kind: String,
    /// high, medium or low.
    pub severity: String,
    /// Root-relative path with forward slashes; folders end with `/`.
    pub path: String,
    #[serde(default = "default_line", skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// remove, clean or review.
    pub action: String,
    /// English explanation. It never contains a matched secret value.
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ShareSummary {
    pub files_checked: usize,
    pub files_content_scanned: usize,
    pub bytes_scanned: u64,
    pub findings: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
    /// Count of warning findings: unreadable or truncated files, skipped
    /// archive entries, symbolic links and similar limitations.
    pub coverage_gaps: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShareReport {
    pub schema_version: String,
    pub tool_version: String,
    pub target: String,
    /// green, yellow or red.
    pub light: String,
    pub summary: ShareSummary,
    /// Sorted unique paths of files and folders to remove from the share.
    pub files_to_remove: Vec<String>,
    /// Sorted unique paths that contain a secret and should be cleaned.
    pub files_to_clean: Vec<String>,
    pub findings: Vec<ShareFinding>,
}

#[derive(Debug, Clone, Copy)]
struct Meta {
    id: &'static str,
    kind: &'static str,
    severity: &'static str,
    action: &'static str,
    en: &'static str,
    fa: &'static str,
}

const METAS: &[Meta] = &[
    Meta {
        id: "secret.aws_access_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible AWS access key",
        fa: "کلید دسترسی احتمالی AWS",
    },
    Meta {
        id: "secret.aws_secret_access_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible AWS secret access key",
        fa: "کلید محرمانهٔ احتمالی AWS",
    },
    Meta {
        id: "secret.github_token",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible GitHub token",
        fa: "توکن احتمالی GitHub",
    },
    Meta {
        id: "secret.gitlab_token",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible GitLab token",
        fa: "توکن احتمالی GitLab",
    },
    Meta {
        id: "secret.openai_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible OpenAI, Anthropic or compatible API key",
        fa: "کلید API احتمالی سازگار با OpenAI یا Anthropic",
    },
    Meta {
        id: "secret.stripe_live_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible Stripe live key",
        fa: "کلید زندهٔ احتمالی Stripe",
    },
    Meta {
        id: "secret.stripe_webhook_secret",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible Stripe webhook secret",
        fa: "کلید محرمانهٔ احتمالی وب‌هوک Stripe",
    },
    Meta {
        id: "secret.slack_token",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible Slack token",
        fa: "توکن احتمالی Slack",
    },
    Meta {
        id: "secret.slack_webhook",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "Slack incoming webhook URL",
        fa: "نشانی وب‌هوک ورودی Slack",
    },
    Meta {
        id: "secret.discord_webhook",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "Discord webhook URL",
        fa: "نشانی وب‌هوک Discord",
    },
    Meta {
        id: "secret.google_api_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible Google API key",
        fa: "کلید API احتمالی گوگل",
    },
    Meta {
        id: "secret.google_oauth_secret",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible Google OAuth client secret",
        fa: "کلید محرمانهٔ احتمالی OAuth گوگل",
    },
    Meta {
        id: "secret.sendgrid_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible SendGrid API key",
        fa: "کلید API احتمالی SendGrid",
    },
    Meta {
        id: "secret.twilio_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible Twilio API key",
        fa: "کلید API احتمالی Twilio",
    },
    Meta {
        id: "secret.npm_token",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible npm access token",
        fa: "توکن دسترسی احتمالی npm",
    },
    Meta {
        id: "secret.pypi_token",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible PyPI access token",
        fa: "توکن دسترسی احتمالی PyPI",
    },
    Meta {
        id: "secret.huggingface_token",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible Hugging Face access token",
        fa: "توکن دسترسی احتمالی Hugging Face",
    },
    Meta {
        id: "secret.digitalocean_token",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible DigitalOcean access token",
        fa: "توکن دسترسی احتمالی DigitalOcean",
    },
    Meta {
        id: "secret.telegram_bot_token",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible Telegram bot token",
        fa: "توکن احتمالی ربات تلگرام",
    },
    Meta {
        id: "secret.private_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "private key block",
        fa: "بلوک کلید خصوصی",
    },
    Meta {
        id: "secret.putty_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "PuTTY private key content",
        fa: "محتوای کلید خصوصی PuTTY",
    },
    Meta {
        id: "secret.age_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "age secret key",
        fa: "کلید محرمانهٔ age",
    },
    Meta {
        id: "secret.azure_account_key",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "possible Azure storage account key",
        fa: "کلید احتمالی حساب ذخیره‌سازی Azure",
    },
    Meta {
        id: "secret.registry_auth",
        kind: "secret",
        severity: "high",
        action: "clean",
        en: "registry authentication token",
        fa: "توکن احراز هویت مخزن",
    },
    Meta {
        id: "secret.generic_assignment",
        kind: "secret",
        severity: "medium",
        action: "clean",
        en: "possible hardcoded password or credential",
        fa: "رمز یا اعتبارنامهٔ احتمالی در کد",
    },
    Meta {
        id: "secret.url_password",
        kind: "secret",
        severity: "medium",
        action: "clean",
        en: "password or token in a connection URL",
        fa: "رمز یا توکن احتمالی در نشانی اتصال",
    },
    Meta {
        id: "secret.jwt",
        kind: "secret",
        severity: "medium",
        action: "clean",
        en: "possible JSON Web Token (JWT)",
        fa: "توکن احتمالی JWT",
    },
    Meta {
        id: "secret.bearer_token",
        kind: "secret",
        severity: "medium",
        action: "clean",
        en: "possible Bearer token in an Authorization header",
        fa: "توکن احتمالی Bearer در هدر Authorization",
    },
    Meta {
        id: "env_file",
        kind: "env_file",
        severity: "high",
        action: "remove",
        en: "environment file; it holds local settings and often secrets",
        fa: "فایل محیطی؛ تنظیمات محلی و اغلب داده‌های حساس دارد",
    },
    Meta {
        id: "key_file.ssh_private",
        kind: "key_file",
        severity: "high",
        action: "remove",
        en: "SSH private key file",
        fa: "فایل کلید خصوصی SSH",
    },
    Meta {
        id: "key_file.private",
        kind: "key_file",
        severity: "high",
        action: "remove",
        en: "private key or keystore file",
        fa: "فایل کلید خصوصی یا کی‌استور",
    },
    Meta {
        id: "key_file.pem",
        kind: "key_file",
        severity: "high",
        action: "remove",
        en: "PEM file containing a private key",
        fa: "فایل PEM دارای کلید خصوصی",
    },
    Meta {
        id: "credential_file.git",
        kind: "credential_file",
        severity: "high",
        action: "remove",
        en: "Git credential file; it stores usernames or tokens",
        fa: "فایل اعتبارنامهٔ گیت؛ نام کاربری یا توکن ذخیره می‌کند",
    },
    Meta {
        id: "credential_file.netrc",
        kind: "credential_file",
        severity: "high",
        action: "remove",
        en: "netrc file; it stores login credentials",
        fa: "فایل netrc؛ اطلاعات ورود ذخیره می‌کند",
    },
    Meta {
        id: "credential_file.cloud",
        kind: "credential_file",
        severity: "high",
        action: "remove",
        en: "cloud or tool credential file",
        fa: "فایل اعتبارنامهٔ ابری یا ابزار",
    },
    Meta {
        id: "credential_file.pypirc",
        kind: "credential_file",
        severity: "high",
        action: "remove",
        en: "Python package registry credential file",
        fa: "فایل اعتبارنامهٔ مخزن بسته‌های پایتون",
    },
    Meta {
        id: "extra.dependency_dir",
        kind: "extra",
        severity: "medium",
        action: "remove",
        en: "dependency folder; it is large and not needed for sharing",
        fa: "پوشهٔ وابستگی‌ها؛ حجیم است و برای اشتراک‌گذاری لازم نیست",
    },
    Meta {
        id: "extra.build_dir",
        kind: "extra",
        severity: "medium",
        action: "remove",
        en: "build output or generated folder; it can be recreated",
        fa: "خروجی ساخت یا پوشهٔ تولیدشده؛ دوباره ساخته می‌شود",
    },
    Meta {
        id: "extra.cache_dir",
        kind: "extra",
        severity: "medium",
        action: "remove",
        en: "cache or environment folder; it can be recreated",
        fa: "پوشهٔ کش یا محیط؛ دوباره ساخته می‌شود",
    },
    Meta {
        id: "extra.version_control",
        kind: "extra",
        severity: "medium",
        action: "remove",
        en: "version control folder; old commits can contain secrets",
        fa: "پوشهٔ کنترل نسخه؛ کامیت‌های قدیمی می‌توانند دادهٔ حساس داشته باشند",
    },
    Meta {
        id: "extra.editor_dir",
        kind: "extra",
        severity: "low",
        action: "remove",
        en: "editor or IDE metadata folder",
        fa: "پوشهٔ فرادادهٔ ویرایشگر یا IDE",
    },
    Meta {
        id: "extra.os_metadata",
        kind: "extra",
        severity: "low",
        action: "remove",
        en: "operating system metadata file",
        fa: "فایل فرادادهٔ سیستم‌عامل",
    },
    Meta {
        id: "extra.os_metadata_dir",
        kind: "extra",
        severity: "low",
        action: "remove",
        en: "operating system metadata folder",
        fa: "پوشهٔ فرادادهٔ سیستم‌عامل",
    },
    Meta {
        id: "extra.temp",
        kind: "extra",
        severity: "low",
        action: "remove",
        en: "temporary or backup file",
        fa: "فایل موقت یا پشتیبان",
    },
    Meta {
        id: "extra.log",
        kind: "extra",
        severity: "medium",
        action: "remove",
        en: "log file; it may contain paths, tokens or personal data",
        fa: "فایل گزارش؛ ممکن است مسیر، توکن یا دادهٔ شخصی داشته باشد",
    },
    Meta {
        id: "extra.archive",
        kind: "extra",
        severity: "medium",
        action: "remove",
        en: "archive file inside the share target; it may contain old copies or secrets",
        fa: "فایل آرشیو داخل مورد اشتراک؛ ممکن است نسخهٔ قدیمی یا دادهٔ حساس داشته باشد",
    },
    Meta {
        id: "extra.database",
        kind: "extra",
        severity: "medium",
        action: "review",
        en: "local database file; check it has no personal data and is not needed",
        fa: "فایل پایگاه دادهٔ محلی؛ بررسی کنید دادهٔ شخصی ندارد و لازم نیست",
    },
    Meta {
        id: "warning.symbolic_link",
        kind: "warning",
        severity: "medium",
        action: "review",
        en: "link or special entry was not followed; check its target",
        fa: "پیوند یا ورودی ویژه دنبال نشد؛ مقصد آن را بررسی کنید",
    },
    Meta {
        id: "warning.archive_entry",
        kind: "warning",
        severity: "medium",
        action: "review",
        en: "archive entry was skipped during safe extraction and was not scanned",
        fa: "ورودی آرشیو در استخراج امن رد شد و اسکن نشد",
    },
    Meta {
        id: "warning.unreadable",
        kind: "warning",
        severity: "medium",
        action: "review",
        en: "file could not be read and was not scanned",
        fa: "فایل خوانده نشد و اسکن نشد",
    },
    Meta {
        id: "warning.truncated",
        kind: "warning",
        severity: "medium",
        action: "review",
        en: "file is larger than the 64 MiB scan limit; only the first part was scanned",
        fa: "فایل از سقف ۶۴ مگابایتی اسکن بزرگ‌تر است؛ فقط بخش اول اسکن شد",
    },
    Meta {
        id: "warning.long_line",
        kind: "warning",
        severity: "medium",
        action: "review",
        en: "very long line was scanned in chunks; review it manually",
        fa: "خط بسیار بلند قطعه‌قطعه اسکن شد؛ آن را دستی بررسی کنید",
    },
    Meta {
        id: "warning.findings_limit",
        kind: "warning",
        severity: "medium",
        action: "review",
        en: "finding limit reached; remaining items were not listed",
        fa: "سقف یافته‌ها پر شد؛ موارد باقی‌مانده فهرست نشدند",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    None,
    Assignment,
    Url,
}

struct SecretPattern {
    id: &'static str,
    pattern: &'static str,
    filter: Filter,
}

const SECRET_PATTERNS: &[SecretPattern] = &[
    SecretPattern {
        id: "secret.aws_access_key",
        pattern: r"\b(?:AKIA|ASIA|ABIA|ACCA|AGPA|AIDA|AIPA|ANPA|ANVA|APKA|AROA|ASCA)[A-Z0-9]{16}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.aws_secret_access_key",
        pattern: r#"(?i)\baws_?secret_?(?:access_?)?key\b\s*[:=]\s*["']?[A-Za-z0-9/+=]{40}["']?"#,
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.github_token",
        pattern: r"\b(?:(?:gh[pousr]_[A-Za-z0-9]{20,})|(?:github_pat_[A-Za-z0-9_]{20,}))\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.gitlab_token",
        pattern: r"\bgl(?:pat|dt|rt|cbt|ptt)-[A-Za-z0-9_-]{20,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.openai_key",
        pattern: r"\bsk-(?:ant-|proj-|svcacct-|admin-)?[A-Za-z0-9_-]{20,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.stripe_live_key",
        pattern: r"\b(?:sk|rk)_live_[A-Za-z0-9]{16,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.stripe_webhook_secret",
        pattern: r"\bwhsec_[A-Za-z0-9]{24,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.slack_token",
        pattern: r"\bxox[baprs]-[A-Za-z0-9-]{16,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.slack_webhook",
        pattern: r"https://hooks\.slack\.com/services/[A-Za-z0-9/_-]{20,}",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.discord_webhook",
        pattern: r"https://(?:canary\.|ptb\.)?discord(?:app)?\.com/api/webhooks/\d+/[A-Za-z0-9_-]{20,}",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.google_api_key",
        pattern: r"\bAIza[0-9A-Za-z_-]{30,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.google_oauth_secret",
        pattern: r"\bGOCSPX-[A-Za-z0-9_-]{20,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.sendgrid_key",
        pattern: r"\bSG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.twilio_key",
        pattern: r"\bSK[0-9a-fA-F]{32}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.npm_token",
        pattern: r"\bnpm_[A-Za-z0-9]{30,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.pypi_token",
        pattern: r"\bpypi-[A-Za-z0-9_-]{20,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.huggingface_token",
        pattern: r"\bhf_[A-Za-z0-9]{20,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.digitalocean_token",
        pattern: r"\bdo[opr]_v1_[a-f0-9]{40,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.telegram_bot_token",
        pattern: r"\b\d{8,10}:AA[A-Za-z0-9_-]{30,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.private_key",
        pattern: r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |ENCRYPTED |PGP |SSH2 ENCRYPTED )?PRIVATE KEY(?: BLOCK)?-----",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.putty_key",
        pattern: r"PuTTY-User-Key-File-\d+:",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.age_key",
        pattern: r"\bAGE-SECRET-KEY-1[0-9A-Z]{20,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.azure_account_key",
        pattern: r#"(?i)\bAccountKey\s*=\s*[A-Za-z0-9+/]{40,}={0,2}"#,
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.registry_auth",
        pattern: r"(?i)(?:_authToken|_auth)\s*=\s*[A-Za-z0-9+/=_-]{16,}",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.generic_assignment",
        pattern: r#"(?i)(?:\b(?:api[_-]?key|secret[_-]?key|access[_-]?token|auth[_-]?token|refresh[_-]?token|client[_-]?secret|password|passwd|db_password|database_password)\b\s*[:=]\s*["'][^"'\s]{12,}["']|^\s*(?:export\s+)?(?:api[_-]?key|secret[_-]?key|access[_-]?token|auth[_-]?token|refresh[_-]?token|client[_-]?secret|password|passwd|db_password|database_password)\s*[:=]\s*[^\s"'#;,]{12,}\s*$)"#,
        filter: Filter::Assignment,
    },
    SecretPattern {
        id: "secret.url_password",
        pattern: r"(?i)\b(?:https?|ftp|postgres(?:ql)?|mysql|mongodb(?:\+srv)?|redis|rediss|amqp|mssql)://[^/\s:@]+:[^/\s:@]{4,}@[^\s]+",
        filter: Filter::Url,
    },
    SecretPattern {
        id: "secret.jwt",
        pattern: r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b",
        filter: Filter::None,
    },
    SecretPattern {
        id: "secret.bearer_token",
        pattern: r#"(?i)\bAuthorization\s*[:=]\s*["']?Bearer\s+[A-Za-z0-9._~+/=-]{20,}"#,
        filter: Filter::None,
    },
];

struct CompiledRule {
    meta: &'static Meta,
    regex: Regex,
    filter: Filter,
}

fn meta_for(id: &str) -> &'static Meta {
    METAS
        .iter()
        .find(|m| m.id == id)
        .unwrap_or_else(|| panic!("share rule `{id}` has no metadata"))
}

fn compiled_rules() -> &'static [CompiledRule] {
    static RULES: OnceLock<Vec<CompiledRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        SECRET_PATTERNS
            .iter()
            .map(|p| CompiledRule {
                meta: meta_for(p.id),
                regex: Regex::new(p.pattern)
                    .unwrap_or_else(|e| panic!("bad share pattern {}: {e}", p.id)),
                filter: p.filter,
            })
            .collect()
    })
}

struct Collector {
    findings: Vec<ShareFinding>,
    files_checked: usize,
    files_content_scanned: usize,
    bytes_scanned: u64,
    capped: bool,
}

impl Collector {
    fn new() -> Self {
        Self {
            findings: Vec::new(),
            files_checked: 0,
            files_content_scanned: 0,
            bytes_scanned: 0,
            capped: false,
        }
    }

    fn add(&mut self, rule: &str, path: String, line: Option<u32>) -> bool {
        if self.findings.len() >= MAX_FINDINGS {
            self.capped = true;
            return false;
        }
        if self
            .findings
            .iter()
            .any(|f| f.rule == rule && f.path == path && f.line == line)
        {
            return false;
        }
        let meta = meta_for(rule);
        self.findings.push(ShareFinding {
            rule: meta.id.to_string(),
            kind: meta.kind.to_string(),
            severity: meta.severity.to_string(),
            path,
            line,
            action: meta.action.to_string(),
            message: meta.en.to_string(),
        });
        true
    }
}

fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
    )
}

/// Paths in reports are root-relative with forward slashes. Control and
/// bidirectional override characters are replaced so a hostile file name
/// cannot reorder or rewrite terminal and report output.
fn clean_component(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_control() || is_bidi_control(c) {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

fn clean_rel(rel: &str) -> String {
    rel.split('/')
        .map(|s| {
            if s == "." || s == ".." {
                s.to_string()
            } else {
                clean_component(s)
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn is_env_file(base: &str) -> bool {
    if base == ".env" || base == ".envrc" {
        return true;
    }
    let Some(rest) = base.strip_prefix(".env.") else {
        return false;
    };
    !rest.split('.').any(|seg| {
        matches!(
            seg,
            "example" | "sample" | "template" | "dist" | "defaults" | "schema"
        )
    })
}

fn is_ssh_private_name(base: &str) -> bool {
    if base.ends_with(".pub") {
        return false;
    }
    [
        "id_rsa",
        "id_dsa",
        "id_ecdsa",
        "id_ecdsa_sk",
        "id_ed25519",
        "id_ed25519_sk",
        "id_xmss",
    ]
    .iter()
    .any(|p| match base.strip_prefix(p) {
        Some("") => true,
        Some(rest) => rest.starts_with('.') || rest.starts_with('-') || rest.starts_with('_'),
        None => false,
    })
}

fn has_private_extension(base: &str) -> bool {
    [
        ".key",
        ".p12",
        ".pfx",
        ".p8",
        ".jks",
        ".keystore",
        ".ppk",
        ".kdbx",
    ]
    .iter()
    .any(|ext| base.ends_with(ext))
}

fn credential_rule(rel_lower: &str, base: &str) -> Option<&'static str> {
    if base == ".git-credentials" {
        return Some("credential_file.git");
    }
    if base == ".netrc" || base == "_netrc" {
        return Some("credential_file.netrc");
    }
    if base == ".pypirc" {
        return Some("credential_file.pypirc");
    }
    for p in [
        ".aws/credentials",
        ".docker/config.json",
        ".kube/config",
        ".config/gcloud/credentials.db",
        ".config/gcloud/access_tokens.db",
        ".config/gh/hosts.yml",
        ".cargo/credentials",
        ".cargo/credentials.toml",
        ".gem/credentials",
        ".terraform.d/credentials.tfrc.json",
    ] {
        if rel_lower.ends_with(p) {
            return Some("credential_file.cloud");
        }
    }
    if matches!(
        base,
        "application_default_credentials.json"
            | ".vault-token"
            | ".pgpass"
            | ".databrickscfg"
            | "credentials.tfrc.json"
    ) {
        return Some("credential_file.cloud");
    }
    None
}

fn extra_file_rule(base: &str) -> Option<&'static str> {
    if matches!(
        base,
        ".ds_store" | "thumbs.db" | "ehthumbs.db" | "desktop.ini"
    ) {
        return Some("extra.os_metadata");
    }
    if base.ends_with('~')
        || base.starts_with("~$")
        || [
            ".tmp",
            ".temp",
            ".bak",
            ".orig",
            ".old",
            ".swp",
            ".swo",
            ".rej",
            ".part",
            ".crdownload",
        ]
        .iter()
        .any(|ext| base.ends_with(ext))
    {
        return Some("extra.temp");
    }
    if base.ends_with(".log") {
        return Some("extra.log");
    }
    if [
        ".zip", ".7z", ".tar", ".gz", ".tgz", ".bz2", ".tbz2", ".xz", ".txz", ".zst", ".rar",
        ".jar", ".war",
    ]
    .iter()
    .any(|ext| base.ends_with(ext))
    {
        return Some("extra.archive");
    }
    if [
        ".sqlite",
        ".sqlite3",
        ".sqlite-wal",
        ".sqlite-shm",
        ".db",
        ".mdb",
        ".accdb",
        ".realm",
    ]
    .iter()
    .any(|ext| base.ends_with(ext))
    {
        return Some("extra.database");
    }
    None
}

fn dir_rule(name_lower: &str) -> Option<&'static str> {
    if matches!(
        name_lower,
        "node_modules" | "bower_components" | ".pnpm-store" | "jspm_packages" | "pods"
    ) {
        return Some("extra.dependency_dir");
    }
    if matches!(
        name_lower,
        "target"
            | "dist"
            | "build"
            | "coverage"
            | ".next"
            | ".nuxt"
            | ".output"
            | ".svelte-kit"
            | ".astro"
            | ".angular"
            | ".vercel"
            | ".netlify"
            | "storybook-static"
            | "cmakefiles"
            | "deriveddata"
    ) || name_lower.starts_with("cmake-build-")
    {
        return Some("extra.build_dir");
    }
    if matches!(
        name_lower,
        ".venv"
            | "venv"
            | "__pycache__"
            | ".pytest_cache"
            | ".mypy_cache"
            | ".ruff_cache"
            | ".tox"
            | ".nox"
            | ".gradle"
            | ".terraform"
            | ".cache"
            | ".parcel-cache"
            | ".turbo"
            | ".dart_tool"
            | ".pub-cache"
            | ".stack-work"
            | "elm-stuff"
    ) {
        return Some("extra.cache_dir");
    }
    if matches!(name_lower, ".git" | ".svn" | ".hg" | ".bzr" | "_darcs") {
        return Some("extra.version_control");
    }
    if matches!(name_lower, ".idea" | ".vscode" | ".fleet" | ".history") {
        return Some("extra.editor_dir");
    }
    if matches!(
        name_lower,
        ".trash"
            | ".spotlight-v100"
            | ".fseventsd"
            | ".documentrevisions-v100"
            | ".temporaryitems"
            | "$recycle.bin"
            | "system volume information"
    ) || name_lower.starts_with(".trash-")
    {
        return Some("extra.os_metadata_dir");
    }
    None
}

fn file_path_rules(rel_lower: &str, base: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    if is_env_file(base) {
        out.push("env_file");
    }
    if is_ssh_private_name(base) {
        out.push("key_file.ssh_private");
    } else if has_private_extension(base) {
        out.push("key_file.private");
    }
    if let Some(r) = credential_rule(rel_lower, base) {
        out.push(r);
    }
    if let Some(r) = extra_file_rule(base) {
        out.push(r);
    }
    out
}

fn looks_like_placeholder(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    const MARKERS: &[&str] = &[
        "example",
        "placeholder",
        "changeme",
        "change_me",
        "change-me",
        "redacted",
        "dummy",
        "your_",
        "your-",
        "insert_",
        "replace_",
        "xxxx",
        "****",
        "${",
        "{{",
        "<",
        ">",
        "...",
        "todo",
    ];
    if MARKERS.iter().any(|m| lower.contains(m)) {
        return true;
    }
    let mut rest = lower.as_str();
    for prefix in [
        "sk-proj-",
        "sk-ant-",
        "sk-svcacct-",
        "sk-admin-",
        "sk-",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "glpat-",
        "gldt-",
        "glrt-",
        "glcbt-",
        "glptt-",
        "hf_",
        "npm_",
        "pypi-",
        "sg.",
        "xoxb-",
        "xoxp-",
        "xoxa-",
        "xoxr-",
        "xoxs-",
        "aiza",
        "gocspx-",
        "whsec_",
        "age-secret-key-1",
        "doop_v1_",
        "dorp_v1_",
        "dor_v1_",
        "akia",
        "asia",
    ] {
        if let Some(r) = lower.strip_prefix(prefix) {
            rest = r;
            break;
        }
    }
    if [
        "test", "dummy", "fake", "sample", "demo", "mock", "stub", "xxxx", "000000",
    ]
    .iter()
    .any(|p| rest.starts_with(p))
    {
        return true;
    }
    let alnum: Vec<char> = lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if alnum.is_empty() || alnum.iter().all(|c| *c == alnum[0]) {
        return true;
    }
    if lower.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let compact: String = alnum.iter().collect();
    if compact.contains("qwerty") {
        return true;
    }
    // A simple ascending run such as 123456789012 or abcdefabcdef is a
    // placeholder. Real tokens have mixed characters.
    let mut run = 1usize;
    let mut max_run = 1usize;
    let mut prev = '\0';
    for c in compact.chars() {
        if c.is_ascii_alphanumeric() && prev.is_ascii_alphanumeric() {
            let same_class = (prev.is_ascii_digit() && c.is_ascii_digit())
                || (prev.is_ascii_lowercase() && c.is_ascii_lowercase());
            if same_class && (c as u32) == (prev as u32) + 1 {
                run += 1;
                max_run = max_run.max(run);
                prev = c;
                continue;
            }
        }
        run = 1;
        prev = c;
    }
    max_run >= 6
}

fn looks_like_reference(value: &str) -> bool {
    let v = value.trim();
    let lower = v.to_ascii_lowercase();
    lower.starts_with('$')
        || lower.starts_with('%')
        || lower.starts_with('{')
        || lower.starts_with('(')
        || lower.starts_with('[')
        || lower.starts_with("env.")
        || lower.starts_with("process.env")
        || lower.starts_with("os.environ")
        || lower.starts_with("os.getenv")
        || lower.starts_with("getenv")
        || lower.starts_with("system.getenv")
        || lower.starts_with("import.meta.env")
        || lower.starts_with("deno.env")
        || lower.starts_with("std::env")
        || lower.starts_with("env::var")
        || lower.starts_with("vault:")
        || lower.starts_with("secret://")
        || lower.starts_with("op://")
}

fn plausible_secret_value(value: &str) -> bool {
    let v = value
        .trim()
        .trim_matches(['"', '\''])
        .trim_end_matches([';', ',']);
    if v.len() < 12 || looks_like_placeholder(v) || looks_like_reference(v) {
        return false;
    }
    let lower = v.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "password"
            | "passwd"
            | "pass"
            | "secret"
            | "token"
            | "apikey"
            | "api_key"
            | "api-key"
            | "null"
            | "none"
            | "true"
            | "false"
            | "undefined"
            | "required"
            | "optional"
            | "default"
            | "string"
            | "number"
            | "boolean"
    ) {
        return false;
    }
    if [
        "your",
        "my_",
        "my-",
        "enter",
        "insert",
        "replace",
        "put_",
        "put-",
        "add_",
        "add-",
        "set_",
        "set-",
        "use_",
        "use-",
        "the_",
        "some_",
        "todo",
        "fixme",
        "test",
        "demo",
        "sample",
        "example",
        "dummy",
        "fake",
        "mock",
        "stub",
        "placeholder",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
    {
        return false;
    }
    // A value made only of one repeated character or a simple counter is a
    // placeholder, not a credential.
    let chars: Vec<char> = lower
        .chars()
        .filter(|c| !c.is_ascii_punctuation())
        .collect();
    if chars.is_empty() {
        return false;
    }
    if chars.iter().all(|c| *c == chars[0]) {
        return false;
    }
    if chars.iter().all(|c| c.is_ascii_digit() || *c == chars[0])
        && chars.iter().filter(|c| c.is_ascii_digit()).count() >= chars.len().saturating_sub(1)
    {
        return false;
    }
    true
}

fn valid_match(rule: &CompiledRule, line: &str, raw: &str) -> bool {
    if line.contains("[REDACTED") || line.contains("[redacted") {
        return false;
    }
    if looks_like_placeholder(raw) {
        return false;
    }
    match rule.filter {
        Filter::None => {
            if rule.meta.id == "secret.jwt"
                && raw.starts_with("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkw")
            {
                // The canonical jwt.io sample token used in documentation.
                return false;
            }
            true
        }
        Filter::Assignment => {
            let value = raw
                .split_once(['=', ':'])
                .map(|(_, v)| v)
                .unwrap_or("")
                .trim()
                .trim_matches(['"', '\''])
                .trim_end_matches([';', ',']);
            plausible_secret_value(value)
        }
        Filter::Url => {
            let Some((_, rest)) = raw.split_once("://") else {
                return false;
            };
            let Some((userinfo, _)) = rest.split_once('@') else {
                return false;
            };
            let Some((_, pass)) = userinfo.split_once(':') else {
                return false;
            };
            let lower = pass.to_ascii_lowercase();
            if looks_like_placeholder(pass) || pass.starts_with('%') || pass.starts_with('{') {
                return false;
            }
            !matches!(
                lower.as_str(),
                "pass" | "password" | "passwd" | "pwd" | "secret" | "token" | "changeme" | "root"
            )
        }
    }
}

fn is_generic_rule(id: &str) -> bool {
    matches!(
        id,
        "secret.generic_assignment" | "secret.url_password" | "secret.bearer_token"
    )
}

fn scan_reader<R: BufRead>(
    reader: &mut R,
    rel: &str,
    pem_file: bool,
    suppress_key_content: bool,
    c: &mut Collector,
) -> bool {
    let rules = compiled_rules();
    let mut bytes: Vec<u8> = Vec::new();
    let mut line_no: u32 = 1;
    let mut overlap_len = 0usize;
    let mut matched: Vec<bool> = vec![false; rules.len()];
    let mut line_has_specific = false;
    let mut long_line_reported = false;
    let mut pem_flagged = false;
    let mut read_failed = false;
    loop {
        if c.capped || crate::cancel::requested() {
            break;
        }
        let mut part = reader.by_ref().take(MAX_LINE_BYTES as u64);
        match part.read_until(b'\n', &mut bytes) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => {
                read_failed = true;
                break;
            }
        }
        let complete = bytes.ends_with(b"\n") || part.limit() != 0;
        let scan_from = String::from_utf8_lossy(&bytes[..overlap_len.min(bytes.len())]).len();
        let line = String::from_utf8_lossy(&bytes);
        let line = line.trim_end_matches(['\n', '\r']);
        for (ri, rule) in rules.iter().enumerate() {
            if matched[ri] || (is_generic_rule(rule.meta.id) && line_has_specific) {
                continue;
            }
            let mut from = 0usize;
            while let Some(m) = first_match_after(&rule.regex, line, from, scan_from) {
                let raw = &line[m.start()..m.end()];
                let valid = valid_match(rule, line, raw);
                from = m.end();
                if !valid {
                    if from >= line.len() {
                        break;
                    }
                    continue;
                }
                if pem_file
                    && matches!(
                        rule.meta.id,
                        "secret.private_key" | "secret.putty_key" | "secret.age_key"
                    )
                {
                    if !pem_flagged && c.add("key_file.pem", rel.to_string(), None) {
                        pem_flagged = true;
                    }
                    matched[ri] = true;
                    break;
                }
                if suppress_key_content
                    && matches!(
                        rule.meta.id,
                        "secret.private_key" | "secret.putty_key" | "secret.age_key"
                    )
                {
                    matched[ri] = true;
                    break;
                }
                if c.add(rule.meta.id, rel.to_string(), Some(line_no))
                    && !is_generic_rule(rule.meta.id)
                {
                    line_has_specific = true;
                }
                matched[ri] = true;
                break;
            }
        }
        if complete {
            line_no = line_no.saturating_add(1);
            bytes.clear();
            overlap_len = 0;
            matched.fill(false);
            line_has_specific = false;
        } else {
            if !long_line_reported {
                long_line_reported = true;
                c.add("warning.long_line", rel.to_string(), Some(line_no));
            }
            let drop = bytes.len().saturating_sub(OVERLAP_BYTES);
            bytes.drain(..drop);
            overlap_len = bytes.len();
        }
    }
    read_failed
}

enum ContentOutcome {
    Unreadable,
    Binary,
    Scanned { truncated: bool, read_failed: bool },
}

fn scan_file_content(
    path: &Path,
    rel: &str,
    file_len: u64,
    pem_file: bool,
    suppress_key_content: bool,
    c: &mut Collector,
) -> ContentOutcome {
    let Ok(mut file) = std::fs::File::open(path) else {
        return ContentOutcome::Unreadable;
    };
    let mut probe = vec![0u8; BINARY_PROBE_BYTES];
    let mut filled = 0usize;
    while filled < probe.len() {
        match file.read(&mut probe[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return ContentOutcome::Unreadable,
        }
    }
    probe.truncate(filled);
    let truncated = file_len > MAX_FILE_SCAN_BYTES;

    // UTF-16 text (with BOM) contains NUL bytes, so decode it before binary
    // sniffing to keep secrets in UTF-16 configuration files visible.
    let utf16 = if probe.starts_with(&[0xFF, 0xFE]) {
        Some(false)
    } else if probe.starts_with(&[0xFE, 0xFF]) {
        Some(true)
    } else {
        None
    };
    if let Some(big_endian) = utf16 {
        let mut raw = probe;
        let remaining = MAX_FILE_SCAN_BYTES.saturating_sub(raw.len() as u64);
        let _ = (&mut file).take(remaining).read_to_end(&mut raw);
        let body = &raw[2..];
        let mut units: Vec<u16> = body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| {
                if big_endian {
                    u16::from_be_bytes([p[0], p[1]])
                } else {
                    u16::from_le_bytes([p[0], p[1]])
                }
            })
            .collect();
        if units.first() == Some(&0xFEFF) {
            units.remove(0);
        }
        let decoded = String::from_utf16_lossy(&units);
        let bytes = raw.len() as u64;
        c.files_content_scanned += 1;
        c.bytes_scanned = c.bytes_scanned.saturating_add(bytes);
        let mut cursor = Cursor::new(decoded.into_bytes());
        let read_failed = scan_reader(&mut cursor, rel, pem_file, suppress_key_content, c);
        return ContentOutcome::Scanned {
            truncated,
            read_failed,
        };
    }

    if looks_binary(&probe) {
        return ContentOutcome::Binary;
    }
    let remaining = MAX_FILE_SCAN_BYTES.saturating_sub(probe.len() as u64);
    let mut limited = (&mut file).take(remaining);
    let start_bytes = probe.len() as u64;
    let read_failed;
    {
        let mut reader = BufReader::new(Cursor::new(probe).chain(&mut limited));
        read_failed = scan_reader(&mut reader, rel, pem_file, suppress_key_content, c);
    }
    let bytes_read = start_bytes + (remaining - limited.limit());
    c.files_content_scanned += 1;
    c.bytes_scanned = c.bytes_scanned.saturating_add(bytes_read);
    ContentOutcome::Scanned {
        truncated,
        read_failed,
    }
}

fn looks_binary(probe: &[u8]) -> bool {
    if probe.is_empty() {
        return false;
    }
    const MAGIC: &[&[u8]] = &[
        b"\x89PNG\r\n\x1a\n",
        b"\xff\xd8\xff",
        b"GIF87a",
        b"GIF89a",
        b"%PDF-",
        b"PK\x03\x04",
        b"PK\x05\x06",
        b"PK\x07\x08",
        b"\x1f\x8b",
        b"7z\xbc\xaf\x27\x1c",
        b"\x7fELF",
        b"\0asm",
        b"BZh",
        b"\xfd7zXZ\0",
        b"\x28\xb5\x2f\xfd",
    ];
    if MAGIC.iter().any(|sig| probe.starts_with(sig)) {
        return true;
    }
    if probe.contains(&0) {
        return true;
    }
    let controls = probe
        .iter()
        .filter(|&&b| b < 0x09 || (b > 0x0d && b < 0x20) || b == 0x7f)
        .count();
    controls * 10 > probe.len()
}

fn first_match_after<'a>(
    regex: &'a Regex,
    line: &'a str,
    mut from: usize,
    scan_from: usize,
) -> Option<regex::Match<'a>> {
    loop {
        let m = regex.find_at(line, from)?;
        if m.end() > scan_from {
            return Some(m);
        }
        if m.end() <= from {
            return None;
        }
        from = m.end();
    }
}

/// Offline pre-share check for one folder or archive workspace.
pub fn inspect(
    root: &Path,
    label: &str,
    archive_skipped: &[ArchiveSkip],
    tool_version: &str,
) -> ShareReport {
    let mut c = Collector::new();
    for skip in archive_skipped.iter().take(MAX_ARCHIVE_SKIP_FINDINGS) {
        if c.capped || crate::cancel::requested() {
            break;
        }
        let rel = if skip.path.trim().is_empty() {
            "(unknown entry)".to_string()
        } else {
            clean_rel(&skip.path.replace('\\', "/"))
        };
        c.add("warning.archive_entry", rel, None);
    }
    let root_canon = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut visited: BTreeSet<std::path::PathBuf> = BTreeSet::new();
    visited.insert(root_canon.clone());
    let mut stack: Vec<(std::path::PathBuf, String)> = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        if c.capped || crate::cancel::requested() {
            break;
        }
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => {
                let rel = if prefix.is_empty() {
                    ".".to_string()
                } else {
                    format!("{prefix}/")
                };
                c.add("warning.unreadable", rel, None);
                continue;
            }
        };
        let mut entries: Vec<(String, std::path::PathBuf)> = Vec::new();
        for entry in rd {
            if crate::cancel::requested() {
                break;
            }
            match entry {
                Ok(e) => {
                    entries.push((clean_component(&e.file_name().to_string_lossy()), e.path()))
                }
                Err(_) => {
                    let rel = if prefix.is_empty() {
                        ".".to_string()
                    } else {
                        format!("{prefix}/")
                    };
                    c.add("warning.unreadable", rel, None);
                }
            }
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, path) in entries {
            if c.capped || crate::cancel::requested() {
                break;
            }
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let meta = match std::fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => {
                    c.add("warning.unreadable", rel, None);
                    continue;
                }
            };
            let ft = meta.file_type();
            if ft.is_symlink() {
                c.add("warning.symbolic_link", rel, None);
                continue;
            }
            let name_lower = name.to_ascii_lowercase();
            if ft.is_dir() {
                if let Some(rule) = dir_rule(&name_lower) {
                    c.add(rule, format!("{rel}/"), None);
                    continue;
                }
                match std::fs::canonicalize(&path) {
                    Ok(canon) => {
                        if canon.starts_with(&root_canon) && visited.insert(canon.clone()) {
                            stack.push((path, rel));
                        } else {
                            // A link or junction that leaves the target, or
                            // points back into an already visited folder, is
                            // never followed.
                            c.add("warning.symbolic_link", format!("{rel}/"), None);
                        }
                    }
                    Err(_) => {
                        c.add("warning.unreadable", format!("{rel}/"), None);
                    }
                }
                continue;
            }
            if !ft.is_file() {
                c.add("warning.symbolic_link", rel, None);
                continue;
            }
            c.files_checked += 1;
            if c.files_checked == 1 || c.files_checked.is_multiple_of(100) {
                crate::progress::emit("share", c.files_checked as u64, None, None);
            }
            let rel_lower = rel.to_ascii_lowercase();
            let mut suppress_key_content = false;
            for rule in file_path_rules(&rel_lower, &name_lower) {
                if rule.starts_with("key_file.") {
                    suppress_key_content = true;
                }
                c.add(rule, rel.clone(), None);
            }
            let pem_file = name_lower.ends_with(".pem");
            match scan_file_content(
                &path,
                &rel,
                meta.len(),
                pem_file,
                suppress_key_content,
                &mut c,
            ) {
                ContentOutcome::Unreadable => {
                    c.add("warning.unreadable", rel, None);
                }
                ContentOutcome::Binary => {}
                ContentOutcome::Scanned {
                    truncated,
                    read_failed,
                    ..
                } => {
                    if truncated {
                        c.add("warning.truncated", rel.clone(), None);
                    }
                    if read_failed {
                        c.add("warning.unreadable", rel, None);
                    }
                }
            }
        }
    }

    let mut findings = c.findings;
    if c.capped {
        while findings.len() >= MAX_FINDINGS {
            findings.pop();
        }
        let meta = meta_for("warning.findings_limit");
        findings.push(ShareFinding {
            rule: meta.id.to_string(),
            kind: meta.kind.to_string(),
            severity: meta.severity.to_string(),
            path: ".".to_string(),
            line: None,
            action: meta.action.to_string(),
            message: meta.en.to_string(),
        });
    }
    findings.sort_by(|a, b| {
        severity_rank(&a.severity)
            .cmp(&severity_rank(&b.severity))
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.rule.cmp(&b.rule))
    });
    let mut high = 0usize;
    let mut medium = 0usize;
    let mut low = 0usize;
    let mut coverage_gaps = 0usize;
    let mut remove: BTreeSet<String> = BTreeSet::new();
    let mut clean: BTreeSet<String> = BTreeSet::new();
    for f in &findings {
        match f.severity.as_str() {
            "high" => high += 1,
            "medium" => medium += 1,
            _ => low += 1,
        }
        if f.kind == "warning" {
            coverage_gaps += 1;
        }
        if f.action == "remove" {
            remove.insert(f.path.clone());
        } else if f.action == "clean" {
            clean.insert(f.path.clone());
        }
    }
    let light = if high > 0 {
        "red"
    } else if findings.is_empty() {
        "green"
    } else {
        "yellow"
    };
    let any_truncated = c.capped
        || findings
            .iter()
            .any(|f| f.rule == "warning.truncated" || f.rule == "warning.long_line");
    ShareReport {
        schema_version: SHARE_SCHEMA_VERSION.to_string(),
        tool_version: tool_version.to_string(),
        target: label.to_string(),
        light: light.to_string(),
        summary: ShareSummary {
            files_checked: c.files_checked,
            files_content_scanned: c.files_content_scanned,
            bytes_scanned: c.bytes_scanned,
            findings: findings.len(),
            high,
            medium,
            low,
            coverage_gaps,
            truncated: any_truncated,
        },
        files_to_remove: remove.into_iter().collect(),
        files_to_clean: clean.into_iter().collect(),
        findings,
    }
}

fn severity_rank(s: &str) -> u8 {
    match s {
        "high" => 0,
        "medium" => 1,
        _ => 2,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    En,
    Fa,
}

impl Lang {
    fn parse(s: &str) -> Self {
        if s.eq_ignore_ascii_case("fa") {
            Lang::Fa
        } else {
            Lang::En
        }
    }

    fn is_fa(self) -> bool {
        self == Lang::Fa
    }
}

/// Localized display text without source content, including for future rules.
pub fn persian_description(rule: &str) -> Option<&'static str> {
    METAS.iter().find(|m| m.id == rule).map(|m| m.fa)
}

fn text_for(rule: &str, lang: Lang) -> String {
    let meta = meta_for(rule);
    if lang.is_fa() {
        meta.fa.to_string()
    } else {
        meta.en.to_string()
    }
}

fn light_label(light: &str, lang: Lang) -> &'static str {
    match (light, lang) {
        ("red", Lang::En) => "RED - do not share yet",
        ("red", Lang::Fa) => "قرمز - هنوز به اشتراک نگذارید",
        ("yellow", Lang::En) => "YELLOW - review before sharing",
        ("yellow", Lang::Fa) => "زرد - پیش از اشتراک‌گذاری بررسی کنید",
        ("green", Lang::En) => "GREEN - nothing suspicious found",
        ("green", Lang::Fa) => "سبز - مورد مشکوکی پیدا نشد",
        (_, Lang::En) => "UNKNOWN",
        (_, Lang::Fa) => "نامشخص",
    }
}

fn action_label(action: &str, lang: Lang) -> &'static str {
    match (action, lang) {
        ("remove", Lang::En) => "remove",
        ("remove", Lang::Fa) => "حذف",
        ("clean", Lang::En) => "clean",
        ("clean", Lang::Fa) => "پاک‌سازی",
        ("review", Lang::En) => "review",
        ("review", Lang::Fa) => "بررسی",
        (_, Lang::En) => "check",
        (_, Lang::Fa) => "بررسی",
    }
}

fn severity_label(sev: &str, lang: Lang) -> String {
    match (sev, lang) {
        ("high", Lang::Fa) => "زیاد".to_string(),
        ("medium", Lang::Fa) => "متوسط".to_string(),
        ("low", Lang::Fa) => "کم".to_string(),
        (s, _) => s.to_string(),
    }
}

fn paint_light(label: &str, light: &str, color: bool) -> String {
    if !color {
        return label.to_string();
    }
    let code = match light {
        "red" => "1;31",
        "yellow" => "1;33",
        "green" => "1;32",
        _ => "1",
    };
    format!("\x1b[{code}m{label}\x1b[0m")
}

/// Render a share report as human text, JSON, Markdown or self-contained HTML.
/// `format` follows the CLI names; unknown values fall back to text.
pub fn render(report: &ShareReport, format: &str, lang: &str, color: bool) -> String {
    let lang = Lang::parse(lang);
    match format {
        "json" => serde_json::to_string_pretty(report).unwrap_or_else(|_| "{}".into()) + "\n",
        "markdown" => render_markdown(report, lang),
        "html" => render_html(report, lang),
        _ => render_text(report, lang, color),
    }
}

fn render_text(report: &ShareReport, lang: Lang, color: bool) -> String {
    let fa = lang.is_fa();
    let mut out = String::new();
    let title = if fa {
        "بررسی امنیتی پیش از اشتراک‌گذاری VibeLint"
    } else {
        "VibeLint pre-share security check"
    };
    out.push_str(&format!("{title}\n"));
    out.push_str(&format!(
        "{}: {}\n",
        if fa { "مورد بررسی" } else { "Target" },
        escape_terminal(&report.target)
    ));
    let badge = paint_light(light_label(&report.light, lang), &report.light, color);
    out.push_str(&format!(
        "{}: {}\n",
        if fa { "نتیجه" } else { "Result" },
        badge
    ));
    if report.light == "green" {
        out.push_str(if fa {
            "هیچ کلید، فایل محیطی یا فایل اضافه‌ای پیدا نشد. با این حال پیش از ارسال، فایل‌ها را خودتان یک بار مرور کنید.\n"
        } else {
            "No keys, environment files or extra files were found. Still review the files yourself once before sending.\n"
        });
    }

    if !report.files_to_remove.is_empty() {
        out.push_str(&format!(
            "\n{} ({}):\n",
            if fa {
                "این فایل‌ها و پوشه‌ها را پیش از اشتراک‌گذاری حذف کنید"
            } else {
                "Remove these files and folders before sharing"
            },
            report.files_to_remove.len()
        ));
        for p in &report.files_to_remove {
            out.push_str(&format!("  - {}\n", escape_terminal(p)));
        }
    }
    if !report.files_to_clean.is_empty() {
        out.push_str(&format!(
            "\n{} ({}):\n",
            if fa {
                "این فایل‌ها را پاک‌سازی کنید و اگر کلید واقعی بوده آن را باطل و از نو بسازید"
            } else {
                "Clean these files, and rotate the key if it was real"
            },
            report.files_to_clean.len()
        ));
        for p in &report.files_to_clean {
            out.push_str(&format!("  - {}\n", escape_terminal(p)));
        }
    }
    if !report.findings.is_empty() {
        out.push_str(&format!(
            "\n{} ({}):\n",
            if fa { "یافته‌ها" } else { "Findings" },
            report.findings.len()
        ));
        for f in &report.findings {
            let loc = match f.line {
                Some(n) => format!("{}:{}", escape_terminal(&f.path), n),
                None => escape_terminal(&f.path),
            };
            out.push_str(&format!(
                "  [{}] {} ({}, {}): {}\n",
                severity_label(&f.severity, lang),
                loc,
                escape_terminal(&f.rule),
                action_label(&f.action, lang),
                text_for(&f.rule, lang)
            ));
        }
    }
    let s = &report.summary;
    if fa {
        out.push_str(&format!(
            "\nفایل‌های بررسی‌شده: {} فایل ({} فایل به‌صورت متنی اسکن شد), {} بایت.\n",
            s.files_checked, s.files_content_scanned, s.bytes_scanned
        ));
    } else {
        out.push_str(&format!(
            "\nFiles checked: {} ({} scanned as text), {} bytes.\n",
            s.files_checked, s.files_content_scanned, s.bytes_scanned
        ));
    }
    if s.coverage_gaps > 0 {
        out.push_str(&format!(
            "{}: {}.\n",
            if fa {
                "موارد اسکن‌نشده که باید دستی بررسی شوند"
            } else {
                "Coverage gaps that need manual review"
            },
            s.coverage_gaps
        ));
    }
    if s.truncated {
        out.push_str(if fa {
            "برخی موارد به دلیل رسیدن به سقف اسکن، بررسی نشدند؛ هشدارهای بالا را ببینید.\n"
        } else {
            "Some items were not scanned because a limit was reached; see the warnings above.\n"
        });
    }
    out
}

fn render_markdown(report: &ShareReport, lang: Lang) -> String {
    let fa = lang.is_fa();
    let mut out = String::new();
    out.push_str(&format!(
        "# {}\n\n",
        if fa {
            "بررسی امنیتی پیش از اشتراک‌گذاری"
        } else {
            "Pre-share security check"
        }
    ));
    out.push_str(&format!(
        "{}: {}\n\n",
        if fa { "مورد بررسی" } else { "Target" },
        markdown_code(&report.target)
    ));
    out.push_str(&format!(
        "**{}:** {}\n\n",
        if fa { "نتیجه" } else { "Result" },
        light_label(&report.light, lang)
    ));
    if report.light == "green" {
        out.push_str(if fa {
            "هیچ کلید، فایل محیطی یا فایل اضافه‌ای پیدا نشد. با این حال پیش از ارسال، فایل‌ها را خودتان یک بار مرور کنید.\n\n"
        } else {
            "No keys, environment files or extra files were found. Still review the files yourself once before sending.\n\n"
        });
    }
    if !report.files_to_remove.is_empty() {
        out.push_str(&format!(
            "## {} ({})\n\n",
            if fa {
                "پیش از اشتراک‌گذاری حذف کنید"
            } else {
                "Remove before sharing"
            },
            report.files_to_remove.len()
        ));
        for p in &report.files_to_remove {
            out.push_str(&format!("- {}\n", markdown_code(p)));
        }
        out.push('\n');
    }
    if !report.files_to_clean.is_empty() {
        out.push_str(&format!(
            "## {} ({})\n\n",
            if fa {
                "پاک‌سازی کنید و کلید را از نو بسازید"
            } else {
                "Clean and rotate"
            },
            report.files_to_clean.len()
        ));
        for p in &report.files_to_clean {
            out.push_str(&format!("- {}\n", markdown_code(p)));
        }
        out.push('\n');
    }
    if !report.findings.is_empty() {
        out.push_str(&format!(
            "## {} ({})\n\n",
            if fa { "یافته‌ها" } else { "Findings" },
            report.findings.len()
        ));
        for f in &report.findings {
            let loc = match f.line {
                Some(n) => format!("{}:{}", markdown_code(&f.path), n),
                None => markdown_code(&f.path),
            };
            out.push_str(&format!(
                "- **{}** {} ({}): {}\n",
                escape_markdown(&severity_label(&f.severity, lang)),
                loc,
                markdown_code(&f.rule),
                escape_markdown(&text_for(&f.rule, lang))
            ));
        }
    }
    out
}

fn render_html(report: &ShareReport, lang: Lang) -> String {
    let fa = lang.is_fa();
    let mut out = String::new();
    let title = if fa {
        "بررسی امنیتی پیش از اشتراک‌گذاری"
    } else {
        "Pre-share security check"
    };
    out.push_str("<!DOCTYPE html>\n<html lang=\"");
    out.push_str(if fa { "fa" } else { "en" });
    out.push_str("\" dir=\"");
    out.push_str(if fa { "rtl" } else { "ltr" });
    out.push_str("\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str(&format!(
        "<title>{}: {}</title>\n",
        escape_html(title),
        escape_html(&report.target)
    ));
    out.push_str("<style>\n:root{color-scheme:light}\nbody{margin:0;padding:24px 14px 36px;background:#fff8ef;color:#2a1c10;font:16px/1.55 system-ui,Segoe UI,Tahoma,sans-serif}\n.card{max-width:900px;margin:0 auto;background:#fff;border:1px solid #fed7aa;border-radius:14px;padding:22px 24px;box-shadow:0 6px 18px rgba(124,45,18,.06)}\nh1{font-size:1.5rem;margin:0 0 6px}\nh2{font-size:1.1rem;margin:26px 0 8px;color:#7c2d12}\n.meta{color:#6b4f3a;margin:2px 0}\n.light{display:inline-block;margin-top:10px;padding:6px 12px;border-radius:999px;font-weight:700}\n.red{background:#fee2e2;color:#991b1b}\n.yellow{background:#fef3c7;color:#854d0e}\n.green{background:#dcfce7;color:#166534}\nmain{margin:18px 0 0}\nul{margin:6px 0;padding-inline-start:22px}\ncode{background:#fff1e2;border-radius:5px;padding:1px 5px;font-family:ui-monospace,Consolas,monospace;overflow-wrap:anywhere}\ntable{width:100%;border-collapse:collapse;margin-top:8px;font-size:.95rem}\nth,td{text-align:start;padding:8px 10px;border-bottom:1px solid #fde3c8;vertical-align:top}\nth{color:#7c2d12}\n.sev-high{color:#b91c1c;font-weight:700}.sev-medium{color:#a16207;font-weight:700}.sev-low{color:#475569;font-weight:700}\n.sr-only{position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;border:0}\nfooter{margin-top:22px;padding-top:12px;border-top:1px solid #fde3c8}\n.foot{color:#6b4f3a;font-size:.9rem;margin:4px 0}\n@media (max-width:480px){body{padding:12px 10px 24px}.card{padding:18px 14px}}\n</style>\n</head>\n<body>\n<div class=\"card\">\n<header>\n");
    out.push_str(&format!("<h1>{}</h1>\n", escape_html(title)));
    out.push_str(&format!(
        "<p class=\"meta\">{}: <code>{}</code></p>\n",
        if fa { "مورد بررسی" } else { "Target" },
        escape_html(&report.target)
    ));
    out.push_str(&format!(
        "<p class=\"light {}\">{}</p>\n",
        escape_html(&report.light),
        escape_html(light_label(&report.light, lang))
    ));
    out.push_str("</header>\n<main>\n");
    if report.light == "green" {
        out.push_str(&format!(
            "<p>{}</p>\n",
            escape_html(if fa {
                "هیچ کلید، فایل محیطی یا فایل اضافه‌ای پیدا نشد. با این حال پیش از ارسال، فایل‌ها را خودتان یک بار مرور کنید."
            } else {
                "No keys, environment files or extra files were found. Still review the files yourself once before sending."
            })
        ));
    }
    if !report.files_to_remove.is_empty() {
        out.push_str(&format!(
            "<h2>{} ({})</h2>\n<ul>\n",
            escape_html(if fa {
                "پیش از اشتراک‌گذاری حذف کنید"
            } else {
                "Remove before sharing"
            }),
            report.files_to_remove.len()
        ));
        for p in &report.files_to_remove {
            out.push_str(&format!("<li><code>{}</code></li>\n", escape_html(p)));
        }
        out.push_str("</ul>\n");
    }
    if !report.files_to_clean.is_empty() {
        out.push_str(&format!(
            "<h2>{} ({})</h2>\n<ul>\n",
            escape_html(if fa {
                "پاک‌سازی کنید و کلید را از نو بسازید"
            } else {
                "Clean and rotate"
            }),
            report.files_to_clean.len()
        ));
        for p in &report.files_to_clean {
            out.push_str(&format!("<li><code>{}</code></li>\n", escape_html(p)));
        }
        out.push_str("</ul>\n");
    }
    if !report.findings.is_empty() {
        out.push_str(&format!(
            "<h2>{} ({})</h2>\n<table>\n<caption class=\"sr-only\">{}</caption>\n<thead><tr><th scope=\"col\">{}</th><th scope=\"col\">{}</th><th scope=\"col\">{}</th><th scope=\"col\">{}</th></tr></thead>\n<tbody>\n",
            escape_html(if fa { "یافته‌ها" } else { "Findings" }),
            report.findings.len(),
            escape_html(if fa { "یافته‌ها" } else { "Findings" }),
            escape_html(if fa { "شدت" } else { "Severity" }),
            escape_html(if fa { "مسیر" } else { "Path" }),
            escape_html(if fa { "قاعده" } else { "Rule" }),
            escape_html(if fa { "توضیح" } else { "Message" })
        ));
        for f in &report.findings {
            let loc = match f.line {
                Some(n) => format!("{}:{}", escape_html(&f.path), n),
                None => escape_html(&f.path),
            };
            out.push_str(&format!(
                "<tr><td class=\"sev-{}\">{}</td><td><code>{}</code></td><td><code>{}</code></td><td>{} ({})</td></tr>\n",
                escape_html(&f.severity),
                escape_html(&severity_label(&f.severity, lang)),
                loc,
                escape_html(&f.rule),
                escape_html(&text_for(&f.rule, lang)),
                escape_html(action_label(&f.action, lang))
            ));
        }
        out.push_str("</tbody>\n</table>\n");
    }
    out.push_str("</main>\n<footer>\n");
    let s = &report.summary;
    out.push_str(&format!(
        "<p class=\"foot\">{}: {} ({} {}), {} {}</p>\n",
        escape_html(if fa {
            "فایل‌های بررسی‌شده"
        } else {
            "Files checked"
        }),
        s.files_checked,
        s.files_content_scanned,
        escape_html(if fa {
            "فایل به‌صورت متنی اسکن شد"
        } else {
            "scanned as text"
        }),
        s.bytes_scanned,
        escape_html(if fa { "بایت" } else { "bytes" })
    ));
    if s.coverage_gaps > 0 {
        out.push_str(&format!(
            "<p class=\"foot\">{}: {}</p>\n",
            escape_html(if fa {
                "موارد اسکن‌نشده که باید دستی بررسی شوند"
            } else {
                "Coverage gaps that need manual review"
            }),
            s.coverage_gaps
        ));
    }
    if s.truncated {
        out.push_str(&format!(
            "<p class=\"foot\">{}</p>\n",
            escape_html(if fa {
                "برخی موارد به دلیل رسیدن به سقف اسکن، بررسی نشدند؛ هشدارهای بالا را ببینید."
            } else {
                "Some items were not scanned because a limit was reached; see the warnings above."
            })
        ));
    }
    out.push_str("</footer>\n</div>\n</body>\n</html>\n");
    out
}
