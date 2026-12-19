//! Optional online triage. The wire type cannot represent repository strings.
use crate::model::{Mode, Report, Status};
use std::io::{IsTerminal, Write};
use std::process::{Command, Stdio};

const RULES: [&str; 6] = [
    "DEAD001", "DEAD002", "DUP001", "CPLX001", "DEP001", "DEP002",
];
const URL: &str = "https://vibelint.zyrondev.ir/v1/review";

fn metrics(report: &Report) -> [[usize; 2]; 6] {
    let mut counts = [[0; 2]; 6];
    for f in &report.findings {
        if matches!(f.status, Status::Resolved | Status::Unknown) {
            continue;
        }
        if let Some(i) = RULES.iter().position(|r| *r == f.rule_id) {
            counts[i][0] += 1;
            counts[i][1] += usize::from(f.status == Status::Introduced);
        }
    }
    counts
}

fn request(body: &str) -> Option<String> {
    // Use the system client, disable curlrc and redirects, and send only stdin.
    let client = if cfg!(windows) {
        r"C:\Windows\System32\curl.exe"
    } else {
        "/usr/bin/curl"
    };
    let mut child = Command::new(client)
        .args([
            "-q",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--connect-timeout",
            "5",
            "--max-time",
            "35",
            "--max-filesize",
            "32768",
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            URL,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let sent = child.stdin.take()?.write_all(body.as_bytes());
    let out = child.wait_with_output().ok()?;
    if sent.is_err() || !out.status.success() {
        return None;
    }
    let data: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let text = data.get("text")?.as_str()?;
    if text.trim().is_empty() || text.len() > 20000 {
        return None;
    }
    Some(
        text.chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .collect(),
    )
}

pub(crate) fn review(report: &Report, fa: bool, yes: bool) -> Option<String> {
    let counts = metrics(report);
    let t = |en, per| if fa { per } else { en };
    if counts == [[0; 2]; 6] {
        eprintln!(
            "{}",
            t(
                "No active findings. Nothing sent.",
                "یافتهٔ فعالی وجود ندارد. چیزی ارسال نشد."
            )
        );
        return None;
    }
    let body=serde_json::json!({"mode":match report.mode{ Mode::Diff=>"diff",Mode::Scan=>"scan"},"lang":t("en","fa"),"counts":counts}).to_string();
    eprintln!("VibeLint AI · {URL}\n{}\n{}\n{body}",t("Active/new counts only, via Cloudflare and an external AI provider (possible fallback).","فقط تعداد موارد فعال و جدید، از طریق کلادفلر و سرویس هوش مصنوعی خارجی با امکان استفاده از سرویس پشتیبان."),RULES.join(", "));
    if !yes {
        if !std::io::stdin().is_terminal() {
            eprintln!(
                "{}",
                t(
                    "No data sent. Use --ai-confirm for noninteractive consent.",
                    "چیزی ارسال نشد. برای تأیید غیرتعاملی از --ai-confirm استفاده کنید."
                )
            );
            return None;
        }
        eprint!(
            "{}",
            t("Send this summary? [y/N] ", "این خلاصه ارسال شود؟ [y/N] ")
        );
        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).is_err()
            || !matches!(input.trim(), "y" | "Y" | "yes" | "بله")
        {
            return None;
        }
    }
    let answer = request(&body);
    if answer.is_none() {
        eprintln!("{}",t("AI unavailable or quota reached. Keeping the offline report. Check the system curl installation.","سرویس در دسترس نیست یا سهمیه تمام شده است. گزارش محلی حفظ شد. نصب curl را بررسی کنید."));
    }
    answer
}
