//! Subprocess tests for the local MCP server (`vibelint mcp --stdio --root DIR`).
//!
//! The test acts as an independent MCP client: it spawns the real binary,
//! writes newline-delimited JSON-RPC to stdin and reads responses from stdout,
//! checking stdout purity (every line must be a valid JSON-RPC message), the
//! lifecycle (initialize, initialized, ping, tools/list, tools/call,
//! cancellation, EOF shutdown), all six tools, pagination, the session cache,
//! root confinement and tool-level errors.

mod common;

use common::*;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

struct Mcp {
    child: Child,
    stdin: Option<ChildStdin>,
    rx: Receiver<String>,
    stderr_rx: Receiver<String>,
    pending: VecDeque<Value>,
    next_id: u64,
    /// Every stdout line received so far (including consumed ones).
    stdout_log: Vec<String>,
}

impl Mcp {
    fn start(root: &Path) -> Mcp {
        Mcp::start_with_env(root, &[])
    }

    fn start_with_env(root: &Path, env: &[(&str, &str)]) -> Mcp {
        let mut cmd = Command::new(bin());
        cmd.args(["mcp", "--stdio", "--root"])
            .arg(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().expect("spawn vibelint mcp");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let (tx, rx) = mpsc::channel::<String>();
        std::thread::spawn(move || {
            let r = BufReader::new(stdout);
            for line in r.lines() {
                match line {
                    Ok(l) => {
                        if tx.send(l).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        let (etx, erx) = mpsc::channel::<String>();
        std::thread::spawn(move || {
            let r = BufReader::new(stderr);
            for line in r.lines() {
                match line {
                    Ok(l) => {
                        if etx.send(l).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Mcp {
            child,
            stdin: Some(stdin),
            rx,
            stderr_rx: erx,
            pending: VecDeque::new(),
            next_id: 1,
            stdout_log: Vec::new(),
        }
    }

    fn send_line(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("stdin open");
        stdin.write_all(line.as_bytes()).expect("write line");
        stdin.write_all(b"\n").expect("write newline");
        stdin.flush().expect("flush");
    }

    fn send(&mut self, msg: &Value) {
        self.send_line(&msg.to_string());
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    fn read_message(&mut self, timeout: Duration) -> Option<Value> {
        let line = self.rx.recv_timeout(timeout).ok()?;
        self.stdout_log.push(line.clone());
        // Stdout purity: every line must parse as a JSON-RPC 2.0 message.
        let v: Value = serde_json::from_str(&line)
            .unwrap_or_else(|e| panic!("stdout line is not valid JSON ({e}): {line:?}"));
        assert_eq!(
            v["jsonrpc"], "2.0",
            "stdout line is not JSON-RPC 2.0: {line}"
        );
        Some(v)
    }

    fn response(&mut self, id: u64, timeout: Duration) -> Option<Value> {
        if let Some(pos) = self
            .pending
            .iter()
            .position(|m| m["id"].as_u64() == Some(id))
        {
            return self.pending.remove(pos);
        }
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let msg = self.read_message(deadline - now)?;
            if msg["id"].as_u64() == Some(id)
                && (msg.get("result").is_some() || msg.get("error").is_some())
            {
                return Some(msg);
            }
            self.pending.push_back(msg);
        }
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        self.response(id, Duration::from_secs(60))
            .unwrap_or_else(|| panic!("no response to {method} (id {id}) within 60s"))
    }

    fn request_with_id(&mut self, id: u64, method: &str, params: Value) {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
    }

    fn handshake(&mut self) -> Value {
        let r = self.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "vibelint-subprocess-tests", "version": "0.2.0"}
            }),
        );
        assert!(r.get("error").is_none(), "initialize failed: {r}");
        self.notify("notifications/initialized", json!({}));
        r["result"].clone()
    }

    fn call_tool(&mut self, name: &str, args: Value) -> Value {
        let r = self.request("tools/call", json!({"name": name, "arguments": args}));
        assert!(
            r.get("error").is_none(),
            "tools/call {name} protocol error: {r}"
        );
        r["result"].clone()
    }

    fn ping(&mut self) {
        let r = self.request("ping", json!({}));
        assert!(r.get("error").is_none(), "ping failed: {r}");
    }

    fn stderr_text(&mut self) -> String {
        let mut out = String::new();
        while let Ok(l) = self.stderr_rx.try_recv() {
            out.push_str(&l);
            out.push('\n');
        }
        out
    }

    /// Close stdin (EOF) and wait for the process to exit.
    fn shutdown(&mut self) -> (Option<i32>, String) {
        drop(self.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => {
                    // Drain stdout: after EOF shutdown, nothing else may be printed
                    // on a bad server; valid trailing messages are fine to ignore.
                    let extra: Vec<String> = self.rx.try_iter().collect();
                    for l in &extra {
                        let v: Value = serde_json::from_str(l)
                            .unwrap_or_else(|e| panic!("non-JSON stdout after EOF: {e}: {l:?}"));
                        assert_eq!(v["jsonrpc"], "2.0");
                    }
                    let err = self.stderr_text();
                    return (status.code(), err);
                }
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = self.child.kill();
                        panic!("vibelint mcp did not exit after stdin EOF");
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(e) => panic!("wait failed: {e}"),
            }
        }
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn text(res: &Value) -> String {
    res["content"][0]["text"].as_str().unwrap_or("").to_string()
}

fn structured(res: &Value) -> &Value {
    &res["structuredContent"]
}

fn is_error(res: &Value) -> bool {
    res["isError"].as_bool().unwrap_or(false)
}

fn assert_tool_error(res: &Value, code: &str) -> String {
    assert!(
        is_error(res),
        "expected tool error `{code}`, got: {}",
        serde_json::to_string(res).unwrap_or_default()
    );
    assert_eq!(
        res["structuredContent"]["error"]["code"].as_str(),
        Some(code),
        "unexpected error payload: {}",
        serde_json::to_string(res).unwrap_or_default()
    );
    let t = text(res);
    assert!(t.contains(&format!("error [{code}]")), "text: {t}");
    t
}

fn polyglot_root() -> std::path::PathBuf {
    std::fs::canonicalize(fixtures().join("polyglot")).expect("polyglot fixture")
}

// ---------------------------------------------------------------------------
// Lifecycle, discovery, stdout purity
// ---------------------------------------------------------------------------

#[test]
fn handshake_ping_list_tools_and_clean_eof_shutdown() {
    let root = TempDir::new("mcp-life");
    root.write("src/app.js", "export function run(x) { return x + 1; }\n");
    let mut m = Mcp::start(&root.path);
    let init = m.handshake();
    assert_eq!(init["serverInfo"]["name"], "vibelint");
    assert_eq!(init["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(init["protocolVersion"], "2025-06-18");
    assert!(init["capabilities"]["tools"].is_object());
    assert!(init["instructions"].as_str().unwrap_or("").len() > 20);

    m.ping();

    let list = m.request("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        vec![
            "vibelint_scan",
            "vibelint_diff",
            "vibelint_explain_rule",
            "vibelint_get_finding",
            "vibelint_readiness",
            "vibelint_compare"
        ]
    );
    for t in tools {
        assert!(t["description"].as_str().unwrap().len() > 60, "{t}");
        assert_eq!(t["inputSchema"]["type"], "object");
        assert_eq!(t["inputSchema"]["additionalProperties"], false);
        assert_eq!(t["annotations"]["readOnlyHint"], true);
        assert_eq!(t["annotations"]["destructiveHint"], false);
        assert_eq!(t["annotations"]["openWorldHint"], false);
        assert!(
            t["inputSchema"]["examples"].is_array(),
            "tool schema should carry example inputs: {t}"
        );
    }
    let scan_schema = &tools[0]["inputSchema"]["properties"];
    assert!(scan_schema["path"]["description"]
        .as_str()
        .unwrap()
        .contains("fixed root"));
    assert!(scan_schema["page"]["minimum"].is_number());
    assert_eq!(scan_schema["page_size"]["maximum"], 100);
    assert!(tools[1]["inputSchema"]["properties"]["base"].is_object());
    assert!(tools[1]["inputSchema"]["examples"].is_array());
    assert!(tools[0]["inputSchema"]["examples"].is_array());
    assert_eq!(tools[2]["inputSchema"]["required"], json!(["rule_id"]));
    assert_eq!(
        tools[3]["inputSchema"]["required"],
        json!(["report_id", "finding_id"])
    );
    let readiness_props = tools[4]["inputSchema"]["properties"]
        .as_object()
        .expect("readiness properties");
    for key in ["path", "advisory_db", "exceptions", "refresh"] {
        assert!(
            readiness_props.contains_key(key),
            "readiness schema missing {key}"
        );
    }
    assert!(tools[4]["inputSchema"].get("required").is_none());
    assert!(tools[5]["inputSchema"]["properties"]["base"].is_object());
    assert!(tools[5]["inputSchema"]["properties"]["current"].is_object());
    assert!(tools[5]["inputSchema"]["properties"].get("path").is_none());
    assert_eq!(
        tools[5]["inputSchema"]["required"],
        json!(["base", "current"])
    );
    assert_eq!(
        tools[5]["inputSchema"]["properties"]["page_size"]["maximum"],
        100
    );

    let (code, stderr) = m.shutdown();
    assert_eq!(
        code,
        Some(0),
        "clean shutdown should exit 0; stderr: {stderr}"
    );
}

#[test]
fn scan_accepts_archives_inside_root_and_rejects_diff_archive() {
    use std::io::Write as _;
    let root = TempDir::new("mcp-archive");
    // Build a real ZIP inside the fixed root without needing a folder scan.
    let zip_path = root.join("bundle.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zw.start_file("Project/package.json", opts).unwrap();
        zw.write_all(br#"{"name":"bundle","main":"src/index.ts"}"#)
            .unwrap();
        zw.start_file("Project/src/index.ts", opts).unwrap();
        zw.write_all(b"function unusedLocal() {\n  return 1;\n}\nconsole.log(1);\n")
            .unwrap();
        zw.finish().unwrap();
    }
    // A file with a RAR signature but no supported extractor.
    let rar = root.join("bad.rar");
    std::fs::write(&rar, b"Rar!\x1a\x07\x00padding").unwrap();

    let cli = json(&run(&[
        "scan",
        zip_path.to_str().unwrap(),
        "--format",
        "json",
    ]));
    let mut m = Mcp::start(&root.path);
    m.handshake();
    let p1 = m.call_tool(
        "vibelint_scan",
        json!({"path": "bundle.zip", "page": 1, "page_size": 25}),
    );
    assert!(!is_error(&p1), "{}", text(&p1));
    let s1 = structured(&p1);
    assert_eq!(s1["findings"], cli["findings"]);
    assert!(s1["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "DEAD002" && f["location"]["path"] == "src/index.ts"));
    assert_eq!(s1["coverage"]["analyzed"], cli["coverage"]["analyzed"]);
    assert_eq!(s1["coverage"]["failed"], cli["coverage"]["failed"]);
    let report_text = text(&p1);
    assert!(!report_text.contains("vibelint-archive-"), "{report_text}");
    assert!(s1["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["code"] == "archive" && d["message"].as_str().unwrap().contains("bundle.zip")));

    // Second call hits the in-memory content cache with the same report_id.
    let p2 = m.call_tool("vibelint_scan", json!({"path": "bundle.zip"}));
    let s2 = structured(&p2);
    assert_eq!(s2["report_id"], s1["report_id"]);
    assert_eq!(s2["cache"]["hit"], true);

    // Archive has no Git history: diff must fail with an explicit tool error.
    let d = m.call_tool("vibelint_diff", json!({"path": "bundle.zip"}));
    assert!(is_error(&d), "{}", text(&d));
    assert!(text(&d).contains("archive-no-git"), "{}", text(&d));

    // RAR is detected by signature and rejected as unsupported.
    let r = m.call_tool("vibelint_scan", json!({"path": "bad.rar"}));
    assert!(is_error(&r), "{}", text(&r));
    assert!(text(&r).contains("unsupported-archive"), "{}", text(&r));

    // Attempts to escape the fixed root are still rejected.
    let esc = m.call_tool("vibelint_scan", json!({"path": "../bundle.zip"}));
    assert!(is_error(&esc), "{}", text(&esc));
    assert!(text(&esc).contains("path-outside-root"), "{}", text(&esc));
    let _ = m.shutdown();
}

#[test]
fn no_subcommand_or_missing_flags_fail_with_exit_2() {
    let o = run(&["mcp", "--root", "."]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("--stdio"));
    let o = run(&["mcp", "--stdio", "--root", "relative/path"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("absolute"));
    let o = run(&[
        "mcp",
        "--stdio",
        "--root",
        "Z:\\definitely\\missing\\dir\\xyz",
    ]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    // --help works and documents the transport and root.
    let h = run(&["mcp", "--help"]);
    assert_eq!(code(&h), 0);
    let s = stdout(&h);
    assert!(s.contains("--stdio") && s.contains("--root"));
}

// ---------------------------------------------------------------------------
// vibelint_scan: pagination, cache, filters, consistency with CLI JSON
// ---------------------------------------------------------------------------

#[test]
fn scan_paginates_caches_filters_and_matches_cli_json() {
    let root = polyglot_root();
    let cli = json(&run(&["scan", root.to_str().unwrap(), "--format", "json"]));
    let cli_findings = cli["findings"].as_array().unwrap();
    let total = cli_findings.len();
    assert!(
        total >= 11,
        "polyglot fixture should have findings: {total}"
    );

    let mut m = Mcp::start(&root);
    m.handshake();

    // Page 1
    let p1 = m.call_tool(
        "vibelint_scan",
        json!({"path": ".", "page": 1, "page_size": 5}),
    );
    assert!(!is_error(&p1), "{}", text(&p1));
    let s1 = structured(&p1).clone();
    let report_id = s1["report_id"].as_str().unwrap().to_string();
    assert!(
        report_id.starts_with("RPT-") && report_id.len() == 20,
        "{report_id}"
    );
    assert_eq!(s1["mode"], "scan");
    assert_eq!(s1["path"], ".");
    assert_eq!(s1["page"], 1);
    assert_eq!(s1["page_size"], 5);
    assert_eq!(s1["next_page"], 2);
    assert_eq!(s1["truncated"], true);
    assert_eq!(s1["totals"]["findings_in_report"], total);
    assert_eq!(s1["totals"]["matched"], total);
    assert_eq!(s1["totals"]["returned"], 5);
    assert_eq!(s1["findings"].as_array().unwrap().len(), 5);
    assert_eq!(s1["cache"]["hit"], false);
    assert_eq!(s1["cache"]["stored"], true);
    assert_eq!(s1["coverage"]["analyzed"], cli["coverage"]["analyzed"]);
    assert_eq!(s1["coverage"]["failed"], cli["coverage"]["failed"]);
    assert!(s1["notes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().contains("untrusted")));
    // Findings are the exact CLI JSON finding objects, in the same order.
    for (i, f) in s1["findings"].as_array().unwrap().iter().enumerate() {
        assert_eq!(f, &cli_findings[i], "finding {i} differs from CLI JSON");
    }
    let t1 = text(&p1);
    assert!(t1.contains("VibeLint scan"), "{t1}");
    assert!(t1.contains(&report_id));
    assert!(t1.contains("More results: repeat this call"));
    assert!(t1.contains("vibelint_get_finding"));
    assert!(t1.contains("untrusted data"));

    // Pages 2 and 3 reuse the cached report (cache.hit true, same report_id).
    let p2 = m.call_tool(
        "vibelint_scan",
        json!({"path": ".", "page": 2, "page_size": 5}),
    );
    let s2 = structured(&p2);
    assert_eq!(s2["report_id"], report_id.as_str());
    assert_eq!(s2["cache"]["hit"], true);
    assert_eq!(s2["page"], 2);
    assert_eq!(s2["next_page"], 3);
    for (i, f) in s2["findings"].as_array().unwrap().iter().enumerate() {
        assert_eq!(f, &cli_findings[5 + i]);
    }
    let p3 = m.call_tool(
        "vibelint_scan",
        json!({"path": ".", "page": 3, "page_size": 5}),
    );
    let s3 = structured(&p3);
    assert_eq!(s3["report_id"], report_id.as_str());
    assert_eq!(s3["cache"]["hit"], true);
    let last = s3["findings"].as_array().unwrap().len();
    assert_eq!(last, total - 10);
    assert!(s3["next_page"].is_null());
    assert_eq!(s3["truncated"], false);
    assert!(text(&p3).contains("last page"));

    // Page beyond the end: empty list, honest page info, no error.
    let p9 = m.call_tool(
        "vibelint_scan",
        json!({"path": ".", "page": 9, "page_size": 5}),
    );
    assert!(!is_error(&p9));
    assert_eq!(structured(&p9)["findings"].as_array().unwrap().len(), 0);
    assert_eq!(structured(&p9)["pages"], 3);
    assert!(text(&p9).contains("No findings on page 9"));

    // refresh=true re-runs the analysis (cache.hit false) and yields the same id.
    let pr = m.call_tool(
        "vibelint_scan",
        json!({"path": ".", "page": 1, "page_size": 5, "refresh": true}),
    );
    assert_eq!(structured(&pr)["cache"]["hit"], false);
    assert_eq!(structured(&pr)["report_id"], report_id.as_str());

    // Filters: severity, rule, category, language, only.
    let pf = m.call_tool(
        "vibelint_scan",
        json!({"severity": ["medium"], "rule": ["DEAD001"], "page_size": 100}),
    );
    let sf = structured(&pf);
    let matching: Vec<&Value> = cli_findings
        .iter()
        .filter(|f| f["severity"] == "medium" && f["rule_id"] == "DEAD001")
        .collect();
    assert_eq!(
        sf["findings"].as_array().unwrap().len(),
        matching.len(),
        "{matching:?}"
    );
    assert!(sf["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["severity"] == "medium" && f["rule_id"] == "DEAD001"));
    assert_eq!(sf["report_id"], report_id.as_str());
    assert_eq!(sf["totals"]["matched"], matching.len());
    assert!(sf["totals"]["findings_in_report"].as_u64().unwrap() >= matching.len() as u64);

    let pl = m.call_tool(
        "vibelint_scan",
        json!({"language": ["python"], "page_size": 100}),
    );
    let sl = structured(&pl);
    assert!(!sl["findings"].as_array().unwrap().is_empty());
    assert!(sl["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["location"]["path"].as_str().unwrap().ends_with(".py")));
    // language is also carried in the structured finding payload? The finding
    // objects match the CLI schema exactly, so language is derived, not added.
    let pg = m.call_tool(
        "vibelint_scan",
        json!({"category": ["deps"], "page_size": 100}),
    );
    assert!(structured(&pg)["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["category"] == "deps"));
    let pn = m.call_tool(
        "vibelint_scan",
        json!({"path": ".", "only": ["duplicates"], "page_size": 100}),
    );
    let sn = structured(&pn);
    assert!(!sn["findings"].as_array().unwrap().is_empty());
    assert!(sn["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["category"] == "duplicates"));
    assert_eq!(
        sn["summary"]["visible"],
        sn["findings"].as_array().unwrap().len()
    );
    assert_ne!(
        sn["report_id"],
        report_id.as_str(),
        "only changes the report"
    );

    // Subdirectory scan: paths are relative to that directory.
    let pj = m.call_tool("vibelint_scan", json!({"path": "pyapp", "page_size": 100}));
    let sj = structured(&pj);
    assert_eq!(sj["path"], "pyapp");
    assert!(sj["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| !f["location"]["path"]
            .as_str()
            .unwrap()
            .starts_with("pyapp/")));
    assert!(sj["report_id"].as_str().unwrap().starts_with("RPT-"));
    assert_ne!(sj["report_id"], report_id.as_str());

    // Zero-match filter: genuine empty result, not an error.
    let pz = m.call_tool(
        "vibelint_scan",
        json!({"severity": ["high"], "rule": ["DEP002"]}),
    );
    assert!(!is_error(&pz));
    assert_eq!(structured(&pz)["findings"].as_array().unwrap().len(), 0);
    assert_eq!(structured(&pz)["totals"]["matched"], 0);

    // Repeated identical calls: stable IDs and identical structured findings.
    let a = m.call_tool("vibelint_scan", json!({"page": 1, "page_size": 5}));
    let b = m.call_tool("vibelint_scan", json!({"page": 1, "page_size": 5}));
    assert_eq!(structured(&a)["findings"], structured(&b)["findings"]);
    assert_eq!(structured(&b)["cache"]["hit"], true);

    let (code, stderr) = m.shutdown();
    assert_eq!(code, Some(0), "stderr: {stderr}");
}

// ---------------------------------------------------------------------------
// vibelint_get_finding
// ---------------------------------------------------------------------------

#[test]
fn get_finding_returns_details_groups_and_clear_errors() {
    let root = polyglot_root();
    let cli = json(&run(&["scan", root.to_str().unwrap(), "--format", "json"]));
    let cli_findings = cli["findings"].as_array().unwrap();
    let mut m = Mcp::start(&root);
    m.handshake();
    let scan = m.call_tool("vibelint_scan", json!({"page_size": 100}));
    let s = structured(&scan).clone();
    let report_id = s["report_id"].as_str().unwrap().to_string();
    let findings = s["findings"].as_array().unwrap();

    // A plain finding (DEAD002) — full evidence and rule doc.
    let dead = findings.iter().find(|f| f["rule_id"] == "DEAD002").unwrap();
    let dead_id = dead["id"].as_str().unwrap();
    let r = m.call_tool(
        "vibelint_get_finding",
        json!({"report_id": report_id, "finding_id": dead_id}),
    );
    assert!(!is_error(&r), "{}", text(&r));
    let g = structured(&r);
    assert_eq!(g["report_id"], report_id.as_str());
    assert_eq!(g["finding_id"], dead_id);
    assert_eq!(g["mode"], "scan");
    assert_eq!(g["path"], ".");
    assert_eq!(&g["finding"], dead);
    assert_eq!(g["rule"]["rule_id"], "DEAD002");
    assert!(g["rule"]["limitations"].as_array().unwrap().len() >= 2);
    assert_eq!(g["group"]["grouped"], false);
    assert_eq!(g["group"]["member_count"], 1);
    let t = text(&r);
    assert!(t.contains(dead_id) && t.contains("Evidence:") && t.contains("Suggestion:"));
    assert!(t.contains("untrusted"));

    // A grouped finding (DUP001): members include primary + related locations.
    let dup = findings.iter().find(|f| f["rule_id"] == "DUP001").unwrap();
    let dup_id = dup["id"].as_str().unwrap();
    let gd = m.call_tool(
        "vibelint_get_finding",
        json!({"report_id": report_id, "finding_id": dup_id}),
    );
    let gs = structured(&gd);
    assert_eq!(gs["group"]["grouped"], true);
    let related = dup["related_locations"].as_array().unwrap().len();
    assert!(related >= 1);
    assert_eq!(gs["group"]["member_count"], related + 1);
    let members = gs["group"]["members"].as_array().unwrap();
    assert_eq!(members[0]["role"], "primary");
    assert!(members[1..].iter().all(|m| m["role"] == "related"));
    assert!(text(&gd).contains("Group members"));

    // Ability to fetch a finding that was not on the returned page.
    let page1 = m.call_tool("vibelint_scan", json!({"page": 1, "page_size": 2}));
    let ref_id = structured(&page1)["report_id"]
        .as_str()
        .unwrap()
        .to_string();
    let last_id = cli_findings.last().unwrap()["id"].as_str().unwrap();
    let gl = m.call_tool(
        "vibelint_get_finding",
        json!({"report_id": ref_id, "finding_id": last_id}),
    );
    assert!(!is_error(&gl), "{}", text(&gl));
    assert_eq!(structured(&gl)["finding"]["id"], last_id);

    // Errors: bad formats, unknown report, unknown finding, missing args.
    let e = m.call_tool(
        "vibelint_get_finding",
        json!({"report_id": "RPT-123", "finding_id": dead_id}),
    );
    assert_tool_error(&e, "invalid-report-id");
    let e = m.call_tool(
        "vibelint_get_finding",
        json!({"report_id": report_id, "finding_id": "VL-nope"}),
    );
    assert_tool_error(&e, "invalid-finding-id");
    let e = m.call_tool(
        "vibelint_get_finding",
        json!({"report_id": "RPT-0000000000000000", "finding_id": dead_id}),
    );
    let t = assert_tool_error(&e, "report-not-found");
    assert!(t.contains("session cache"));
    let e = m.call_tool(
        "vibelint_get_finding",
        json!({"report_id": report_id, "finding_id": "VL-000000000000"}),
    );
    let t = assert_tool_error(&e, "finding-not-found");
    assert!(t.contains(&report_id));
    assert!(e["structuredContent"]["error"]["hint"].is_string());
    let e = m.call_tool("vibelint_get_finding", json!({"report_id": report_id}));
    assert_tool_error(&e, "invalid-arguments");
    let e = m.call_tool("vibelint_get_finding", json!({}));
    assert_tool_error(&e, "invalid-arguments");

    // The session still works after tool errors.
    m.ping();
    let again = m.call_tool("vibelint_scan", json!({"page_size": 100}));
    assert_eq!(structured(&again)["report_id"], report_id.as_str());
    let _ = m.shutdown();
}

// ---------------------------------------------------------------------------
// vibelint_explain_rule
// ---------------------------------------------------------------------------

#[test]
fn explain_rule_covers_all_rules_and_rejects_unknown() {
    let root = polyglot_root();
    let mut m = Mcp::start(&root);
    m.handshake();
    for rid in [
        "DEAD001", "DEAD002", "DUP001", "CPLX001", "DEP001", "DEP002",
    ] {
        let r = m.call_tool("vibelint_explain_rule", json!({"rule_id": rid}));
        assert!(!is_error(&r), "{rid}: {}", text(&r));
        let s = structured(&r);
        assert_eq!(s["rule_id"], rid);
        assert!(s["title"].as_str().unwrap().len() > 4);
        assert!(s["purpose"].as_str().unwrap().len() > 20);
        assert!(!s["languages"].as_array().unwrap().is_empty());
        assert!(!s["evidence"].as_array().unwrap().is_empty());
        assert!(!s["limitations"].as_array().unwrap().is_empty());
        assert!(s["remediation"].as_str().unwrap().len() > 10);
        assert!(!s["severity"].as_str().unwrap().is_empty());
        let t = text(&r);
        assert!(t.contains(rid) && t.contains("Limitations:") && t.contains("Remediation:"));
    }
    // DEP002 stays JS/TS only.
    let dep2 = m.call_tool("vibelint_explain_rule", json!({"rule_id": "DEP002"}));
    let langs: Vec<&str> = structured(&dep2)["languages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(langs, vec!["javascript", "typescript", "jsx", "tsx"]);
    // Case-insensitive.
    let lower = m.call_tool("vibelint_explain_rule", json!({"rule_id": "dead002"}));
    assert_eq!(structured(&lower)["rule_id"], "DEAD002");
    // Unknown rule and missing argument are tool errors; session stays alive.
    let e = m.call_tool("vibelint_explain_rule", json!({"rule_id": "NOPE001"}));
    let t = assert_tool_error(&e, "unknown-rule");
    assert!(t.contains("DEAD001"));
    let e = m.call_tool("vibelint_explain_rule", json!({}));
    assert_tool_error(&e, "invalid-arguments");
    let e = m.call_tool("vibelint_explain_rule", json!({"rule_id": 5}));
    assert_tool_error(&e, "invalid-arguments");
    let e = m.call_tool(
        "vibelint_explain_rule",
        json!({"rule_id": "DEAD002", "extra": true}),
    );
    assert_tool_error(&e, "invalid-arguments");
    m.ping();
    // Unknown tool is a protocol-level JSON-RPC error, not a tool result.
    let r = m.request(
        "tools/call",
        json!({"name": "vibelint_nope", "arguments": {}}),
    );
    assert!(r.get("error").is_some(), "{r}");
    assert_eq!(r["error"]["code"], -32602);
    m.ping();
    let _ = m.shutdown();
}

// ---------------------------------------------------------------------------
// vibelint_diff
// ---------------------------------------------------------------------------

#[test]
fn diff_reports_statuses_matches_cli_and_survives_errors() {
    if !git_available() {
        eprintln!("git not available; skipping diff MCP test");
        return;
    }
    let root = TempDir::new("mcp-diff");
    root.write("src/main.ts", "import { total } from \"./money\";\nimport { legacy } from \"./legacy\";\nconsole.log(total(100, 5), legacy());\n");
    root.write("src/money.ts", "export function total(price: number, rate: number) {\n  const fee = price * rate / 100;\n  const subtotal = price + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    root.write(
        "src/legacy.ts",
        "export function legacy() { return \"v1\"; }\n",
    );
    root.write("src/quote.ts", "export function quote(price: number, rate: number) {\n  const fee = price * rate / 100;\n  const subtotal = price + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    git_init(&root.path);
    git_commit_all(&root.path, "base");
    // Change: legacy is no longer imported (introduced DEAD001), quote's
    // duplicate body is changed (resolved DUP001).
    root.write(
        "src/main.ts",
        "import { total } from \"./money\";\nconsole.log(total(100, 5));\n",
    );
    root.write("src/quote.ts", "export function quote(price: number, rate: number) {\n  const fee = price * rate / 100;\n  const subtotal = price - fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");

    let cli = run_in(
        &root.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_ne!(code(&cli), 2, "{}", stderr(&cli));
    let cli_j = json(&cli);
    let cli_findings = cli_j["findings"].as_array().unwrap();

    let mut m = Mcp::start(&root.path);
    m.handshake();
    let res = m.call_tool("vibelint_diff", json!({"base": "HEAD", "page_size": 100}));
    assert!(!is_error(&res), "{}", text(&res));
    let s = structured(&res).clone();
    assert_eq!(s["mode"], "diff");
    assert_eq!(s["base_revision"], "HEAD");
    assert_eq!(s["totals"]["findings_in_report"], cli_findings.len());
    assert_eq!(s["summary"]["introduced"], cli_j["summary"]["introduced"]);
    assert_eq!(s["summary"]["resolved"], cli_j["summary"]["resolved"]);
    assert_eq!(s["summary"]["existing"], cli_j["summary"]["existing"]);
    assert_eq!(s["findings"], cli_j["findings"]);
    assert!(s["summary"]["introduced"].as_u64().unwrap() >= 1);
    assert!(s["summary"]["resolved"].as_u64().unwrap() >= 1);
    let statuses: Vec<&str> = s["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["status"].as_str().unwrap())
        .collect();
    // Introduced findings come first.
    let first_non_intro = statuses
        .iter()
        .position(|x| *x != "introduced")
        .unwrap_or(statuses.len());
    assert!(statuses[..first_non_intro]
        .iter()
        .all(|x| *x == "introduced"));
    assert!(statuses[first_non_intro..]
        .iter()
        .all(|x| *x != "introduced"));
    assert_eq!(s["cache"]["hit"], false);
    let report_id = s["report_id"].as_str().unwrap().to_string();

    // Status filter + introduced-only.
    let intro = m.call_tool(
        "vibelint_diff",
        json!({"status": ["introduced"], "page_size": 100}),
    );
    let si = structured(&intro);
    assert_eq!(si["report_id"], report_id.as_str());
    assert_eq!(si["cache"]["hit"], true);
    assert!(si["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["status"] == "introduced"));
    assert_eq!(
        si["findings"].as_array().unwrap().len() as u64,
        s["summary"]["introduced"].as_u64().unwrap()
    );
    // get_finding works on diff reports too.
    let intro_id = si["findings"][0]["id"].as_str().unwrap();
    let gf = m.call_tool(
        "vibelint_get_finding",
        json!({"report_id": report_id, "finding_id": intro_id}),
    );
    assert!(!is_error(&gf), "{}", text(&gf));
    assert_eq!(structured(&gf)["mode"], "diff");
    assert_eq!(structured(&gf)["base_revision"], "HEAD");
    assert_eq!(structured(&gf)["finding"]["status"], "introduced");

    // Commit the change and compare the clean tree against the new HEAD:
    // no findings are introduced (only pre-existing ones remain).
    git_commit_all(&root.path, "change");
    let head = git(&root.path, &["rev-parse", "HEAD"]).trim().to_string();
    let same = m.call_tool("vibelint_diff", json!({"base": head}));
    assert!(!is_error(&same), "{}", text(&same));
    assert_eq!(structured(&same)["summary"]["introduced"], 0);
    assert_eq!(structured(&same)["base_revision"], head.as_str());
    assert_ne!(structured(&same)["report_id"], report_id.as_str());
    // HEAD~1 now resolves to the base commit with the original statuses.
    let prev = m.call_tool("vibelint_diff", json!({"base": "HEAD~1"}));
    assert!(!is_error(&prev), "{}", text(&prev));
    assert_eq!(
        structured(&prev)["summary"]["introduced"],
        s["summary"]["introduced"]
    );
    assert_eq!(
        structured(&prev)["summary"]["resolved"],
        s["summary"]["resolved"]
    );
    assert_eq!(
        structured(&prev)["findings"].as_array().unwrap().len(),
        s["findings"].as_array().unwrap().len()
    );

    // Missing revision → clear tool error, no crash; session keeps working.
    let e = m.call_tool("vibelint_diff", json!({"base": "no-such-branch-xyz"}));
    let t = assert_tool_error(&e, "invalid-revision");
    assert!(t.contains("no-such-branch-xyz"), "{t}");
    // Rejected revision syntax never reaches Git.
    for bad in [
        "--upload-pack=evil",
        "HEAD..main",
        "HEAD main",
        "-p",
        "HEAD:file",
    ] {
        let e = m.call_tool("vibelint_diff", json!({"base": bad}));
        assert_tool_error(&e, "invalid-revision");
    }
    // Scanning a directory that is not a Git repository.
    let plain = TempDir::new("mcp-nogit");
    plain.write("a.py", "def run():\n    return 1\n");
    let (code, _) = m.shutdown();
    assert_eq!(code, Some(0));
    let mut m2 = Mcp::start(&plain.path);
    m2.handshake();
    let e = m2.call_tool("vibelint_diff", json!({"base": "HEAD"}));
    let t = assert_tool_error(&e, "not-a-git-repository");
    assert!(t.contains("worktree"), "{t}");
    m2.ping();
    let _ = m2.shutdown();
}

// ---------------------------------------------------------------------------
// Root confinement, invalid inputs, malformed messages, limits
// ---------------------------------------------------------------------------

#[test]
fn root_confinement_rejects_escapes_symlinks_files_and_bad_arguments() {
    let root = TempDir::new("mcp-root");
    root.write("src/app.js", "export function run(x) { return x + 1; }\n");
    root.write(
        "src/nested/util.js",
        "export function add(a, b) { return a + b; }\n",
    );
    // A sibling directory outside the fixed root.
    let outside = TempDir::new("mcp-outside");
    outside.write("secret.js", "export function secret() { return 42; }\n");

    let mut m = Mcp::start(&root.path);
    m.handshake();

    let cases = [
        ("../mcp-outside", "path-outside-root"),
        ("src/../../mcp-outside", "path-outside-root"),
        ("/etc", "path-outside-root"),
        ("C:\\Windows", "path-outside-root"),
        ("C:/Windows", "path-outside-root"),
        ("\\\\server\\share", "path-outside-root"),
        (".git", "path-outside-root"),
        (".git/objects", "path-outside-root"),
        ("src/../..", "path-outside-root"),
        ("a/\u{1}b", "invalid-arguments"),
        ("src/app.js", "invalid-arguments"),
        ("does-not-exist", "path-not-found"),
    ];
    for (path, expect) in cases {
        let r = m.call_tool("vibelint_scan", json!({"path": path}));
        assert_tool_error(&r, expect);
    }
    // The fixed root itself (and nested directories) remain usable.
    let ok = m.call_tool("vibelint_scan", json!({"path": "src/nested"}));
    assert!(!is_error(&ok), "{}", text(&ok));
    assert_eq!(structured(&ok)["path"], "src/nested");
    // Backslash-separated relative paths normalize to slash paths.
    let ok2 = m.call_tool("vibelint_scan", json!({"path": "src\\nested"}));
    assert!(!is_error(&ok2), "{}", text(&ok2));
    assert_eq!(structured(&ok2)["path"], "src/nested");

    // Symlink escape (when the platform allows creating a directory symlink).
    #[cfg(windows)]
    let link_ok =
        std::os::windows::fs::symlink_dir(&outside.path, root.path.join("escape")).is_ok();
    #[cfg(unix)]
    let link_ok = std::os::unix::fs::symlink(&outside.path, root.path.join("escape")).is_ok();
    #[cfg(not(any(windows, unix)))]
    let link_ok = false;
    if link_ok {
        let r = m.call_tool("vibelint_scan", json!({"path": "escape"}));
        assert_tool_error(&r, "path-outside-root");
    } else {
        eprintln!(
            "note: directory symlinks not permitted here; symlink escape covered by unit tests"
        );
    }

    // Invalid argument types and unknown arguments.
    let bad_args: Vec<(Value, &str)> = vec![
        (json!({"page": "1"}), "invalid-arguments"),
        (json!({"page": 0}), "invalid-arguments"),
        (json!({"page_size": 0}), "invalid-arguments"),
        (json!({"page_size": 101}), "invalid-arguments"),
        (json!({"page_size": 25.5}), "invalid-arguments"),
        (json!({"severity": ["urgent"]}), "invalid-arguments"),
        (json!({"severity": "low"}), "invalid-arguments"),
        (json!({"rule": ["DEAD999"]}), "invalid-arguments"),
        (json!({"category": ["nope"]}), "invalid-arguments"),
        (json!({"language": ["cobol"]}), "invalid-arguments"),
        (json!({"only": ["nope"]}), "invalid-arguments"),
        (json!({"status": ["introduced"]}), "invalid-arguments"),
        (json!({"base": "HEAD"}), "invalid-arguments"),
        (json!({"refresh": "yes"}), "invalid-arguments"),
        (json!({"unknown_key": true}), "invalid-arguments"),
        (json!({"path": 42}), "invalid-arguments"),
        (json!({"path": "src".repeat(200)}), "invalid-arguments"),
    ];
    for (args, expect) in bad_args {
        let r = m.call_tool("vibelint_scan", args.clone());
        assert_tool_error(&r, expect);
    }
    // Oversized arguments payload.
    let big = serde_json::to_string(&json!({"path": "x".repeat(40_000)})).unwrap();
    let r = m.request(
        "tools/call",
        json!({"name": "vibelint_scan", "arguments": serde_json::from_str::<Value>(&big).unwrap()}),
    );
    let res = r["result"].clone();
    assert_tool_error(&res, "too-large");
    // Wrong argument container type → protocol error from the server's
    // JSON-RPC validation, session stays healthy.
    let r = m.request(
        "tools/call",
        json!({"name": "vibelint_scan", "arguments": [1, 2, 3]}),
    );
    assert!(r.get("error").is_some(), "{r}");
    m.ping();

    // A line that is not JSON at all is dropped without a response (the SDK
    // transport logs it on stderr); the session remains usable.
    m.send_line("{not json");
    assert!(
        m.read_message(Duration::from_millis(400)).is_none(),
        "malformed JSON line should not produce a protocol response"
    );
    m.ping();

    // Missing required JSON-RPC members: still a valid JSON-RPC error.
    m.send_line("{\"jsonrpc\":\"2.0\",\"id\":424242}");
    let msg = m
        .read_message(Duration::from_secs(10))
        .expect("invalid request response");
    assert_eq!(msg["error"]["code"], -32600, "{msg}");
    m.ping();

    // A line beyond the 1 MiB message limit is rejected with Invalid Request
    // (when the request id can be recovered) and does not kill the session.
    let mut oversized =
        String::from("{\"jsonrpc\":\"2.0\",\"id\":777,\"method\":\"ping\",\"params\":{\"x\":\"");
    oversized.push_str(&"a".repeat(1_100_000));
    oversized.push_str("\"}}");
    m.send_line(&oversized);
    let msg = m
        .read_message(Duration::from_secs(10))
        .expect("oversized line response");
    assert_eq!(
        msg["error"]["code"],
        -32600,
        "{}",
        &msg.to_string()[..200.min(msg.to_string().len())]
    );
    m.ping();

    let (code, _stderr) = m.shutdown();
    assert_eq!(code, Some(0));
}

#[test]
fn partial_scans_are_reported_as_partial_not_fatal() {
    let root = TempDir::new("mcp-partial");
    root.write(
        "src/ok.js",
        "export function run(x) { return x + 1; }\nwindow.run = run;\n",
    );
    root.write("src/broken.js", "export function broken( { return ;;\n");
    let mut m = Mcp::start(&root.path);
    m.handshake();
    let r = m.call_tool("vibelint_scan", json!({"page_size": 100}));
    assert!(
        !is_error(&r),
        "partial scans should still return a report: {}",
        text(&r)
    );
    let s = structured(&r);
    assert_eq!(s["coverage"]["failed"], 1);
    assert!(s["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["level"] == "error"));
    let notes: Vec<&str> = s["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert!(notes.iter().any(|n| n.contains("Partial analysis")));
    assert!(text(&r).contains("1 failed"));
    // The report is still cached, so get_finding works.
    let rid = s["report_id"].as_str().unwrap().to_string();
    let res2 = m.call_tool("vibelint_scan", json!({"page_size": 100}));
    assert_eq!(structured(&res2)["cache"]["hit"], true);
    assert_eq!(structured(&res2)["report_id"], rid);
    let _ = m.shutdown();
}

#[test]
fn invalid_config_is_a_tool_error_and_session_survives_fix() {
    let root = TempDir::new("mcp-config");
    root.write(
        "src/app.js",
        "export function run(x) { return x + 1; }\nwindow.run = run;\n",
    );
    root.write("vibelint.toml", "not_a_key = 1\n");
    let mut m = Mcp::start(&root.path);
    m.handshake();
    let r = m.call_tool("vibelint_scan", json!({}));
    let t = assert_tool_error(&r, "invalid-config");
    assert!(t.contains("vibelint.toml"));
    // Fix the config: the same session now works (nothing was corrupted).
    root.write("vibelint.toml", "max_complexity = 10\n");
    let ok = m.call_tool("vibelint_scan", json!({}));
    assert!(!is_error(&ok), "{}", text(&ok));
    // A symlinked vibelint.toml is rejected by the settings loader.
    let _ = std::fs::remove_file(root.path.join("vibelint.toml"));
    let other = TempDir::new("mcp-config-out");
    other.write("cfg.toml", "max_complexity = 10\n");
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(
        other.path.join("cfg.toml"),
        root.path.join("vibelint.toml"),
    )
    .is_ok();
    #[cfg(unix)]
    let linked =
        std::os::unix::fs::symlink(other.path.join("cfg.toml"), root.path.join("vibelint.toml"))
            .is_ok();
    #[cfg(not(any(windows, unix)))]
    let linked = false;
    if linked {
        let r = m.call_tool("vibelint_scan", json!({}));
        assert_tool_error(&r, "invalid-config");
    }
    let _ = m.shutdown();
}

// ---------------------------------------------------------------------------
// Cancellation
// ---------------------------------------------------------------------------

#[test]
fn cancellation_keeps_the_session_healthy() {
    // A moderately large synthetic project so the scan is still running when
    // the cancellation notification arrives.
    let root = TempDir::new("mcp-cancel");
    root.write("vibelint.toml", "max_complexity = 1\n");
    let mut files = Vec::new();
    for i in 0..180 {
        let mut src = String::new();
        for j in 0..40 {
            src.push_str(&format!(
                "export function f{i}_{j}(a, b) {{\n  const v = a + b + {j};\n  if (v > {i}) {{ return v * 2; }}\n  return v;\n}}\n"
            ));
        }
        src.push_str(&format!("window.__m{i} = f{i}_0;\n"));
        let path = format!("src/mod{i:03}.js");
        root.write(&path, &src);
        files.push(path);
    }
    let mut m = Mcp::start(&root.path);
    m.handshake();
    // Warm-up scan so we know the project is analyzable.
    let warm = m.call_tool("vibelint_scan", json!({"page_size": 1}));
    assert!(!is_error(&warm), "{}", text(&warm));
    let cancel_id = 9001u64;
    m.request_with_id(
        cancel_id,
        "tools/call",
        json!({"name": "vibelint_scan", "arguments": {"page_size": 1, "refresh": true}}),
    );
    m.notify(
        "notifications/cancelled",
        json!({"requestId": cancel_id, "reason": "test cancellation"}),
    );
    // The server must answer a ping promptly whether the scan was cancelled or
    // had already completed.
    let ping = m.request("ping", json!({}));
    assert!(ping.get("error").is_none(), "{ping}");
    // A later scan still works and is consistent.
    let after = m.call_tool("vibelint_scan", json!({"page_size": 3}));
    assert!(!is_error(&after), "{}", text(&after));
    assert_eq!(structured(&after)["page_size"], 3);
    assert!(!structured(&after)["findings"]
        .as_array()
        .unwrap()
        .is_empty());
    let (code, stderr) = m.shutdown();
    assert_eq!(code, Some(0), "stderr: {stderr}");
}

// ---------------------------------------------------------------------------
// Diagnostics on stderr only; stdout purity across many calls
// ---------------------------------------------------------------------------

#[test]
fn stdout_stays_protocol_only_across_many_calls() {
    let root = polyglot_root();
    let mut m = Mcp::start(&root);
    m.handshake();
    let mut ids = Vec::new();
    for page in 1..=3 {
        let r = m.call_tool("vibelint_scan", json!({"page": page, "page_size": 4}));
        ids.push(structured(&r)["report_id"].as_str().unwrap().to_string());
        let f = &structured(&r)["findings"][0];
        let fid = f["id"].as_str().unwrap();
        let g = m.call_tool(
            "vibelint_get_finding",
            json!({"report_id": ids[0], "finding_id": fid}),
        );
        assert!(!is_error(&g));
    }
    for rid in ["DEAD001", "DUP001", "DEP001"] {
        let _ = m.call_tool("vibelint_explain_rule", json!({"rule_id": rid}));
    }
    let list = m.request("tools/list", json!({}));
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 6);
    m.ping();
    assert!(ids.iter().all(|i| i == &ids[0]));
    let (code, stderr) = m.shutdown();
    assert_eq!(code, Some(0), "stderr: {stderr}");
    // Every single stdout line observed parsed as JSON-RPC (enforced in
    // read_message); nothing but protocol went to stdout.
    assert!(!m.stdout_log.is_empty());
    assert!(m.stdout_log.iter().all(|l| l.trim_start().starts_with('{')));
}

fn high_token() -> String {
    "ghp_A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8".to_string()
}

fn readiness_fixture(root: &TempDir, prefix: &str) {
    root.write(
        &format!("{prefix}/README.md"),
        "# Ready demo\n\nA small project used to test release readiness through MCP.\n",
    );
    root.write(
        &format!("{prefix}/LICENSE"),
        "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software.\n",
    );
    root.write(&format!("{prefix}/.gitignore"), ".env\ntarget/\n");
    root.write(
        &format!("{prefix}/package.json"),
        "{\"name\":\"ready-demo\",\"main\":\"src/main.ts\",\"dependencies\":{}}\n",
    );
    root.write(
        &format!("{prefix}/src/main.ts"),
        "import { compute } from \"./compute\";\nconsole.log(compute(2, 3));\n",
    );
    root.write(
        &format!("{prefix}/src/compute.ts"),
        "export function compute(a: number, b: number) {\n  const total = a * 3 + b;\n  return total > 10 ? total : total + 1;\n}\n",
    );
    root.write(
        &format!("{prefix}/tests/compute.test.ts"),
        "import { compute } from \"../src/compute\";\nconsole.log(compute(1, 2));\n",
    );
    root.write(
        &format!("{prefix}/report.html"),
        "<html><body>generated report</body></html>\n",
    );
    root.write(
        &format!("{prefix}/.env"),
        "API_KEY=abcdefghijklmnop123456\n",
    );
}

fn assert_dir_empty(dir: &Path) {
    let entries: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read dir {}: {e}", dir.display()))
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        entries.is_empty(),
        "temporary archive workspaces were not cleaned up: {entries:?}"
    );
}

fn list_files_under(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() {
            list_files_under(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn zip_folder_named(src: &Path, zip_path: &Path, wrapper: &str) {
    let file = std::fs::File::create(zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut files = Vec::new();
    list_files_under(src, &mut files);
    files.sort();
    for p in files {
        let rel = p
            .strip_prefix(src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        zw.start_file(format!("{wrapper}/{rel}"), opts).unwrap();
        zw.write_all(&std::fs::read(&p).unwrap()).unwrap();
    }
    zw.finish().unwrap();
}

fn zip_entries(zip_path: &Path, wrapper: &str, entries: &[(&str, &str)]) {
    let file = std::fs::File::create(zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in entries {
        zw.start_file(format!("{wrapper}/{name}"), opts).unwrap();
        zw.write_all(body.as_bytes()).unwrap();
    }
    zw.finish().unwrap();
}

#[test]
fn readiness_tool_matches_cli_caches_waivers_and_never_leaks_secrets() {
    let archive_tmp = TempDir::new("mcp-readiness-archives");
    let root = TempDir::new("mcp-readiness");
    readiness_fixture(&root, "project");
    let token = high_token();
    root.write(
        "project/src/leak.ts",
        &format!("export const token = \"{token}\";\n"),
    );

    let cli = run_in(
        &root.path,
        &["readiness", "project", "--format", "json"],
        &[],
    );
    assert_eq!(code(&cli), 1, "stderr: {}", stderr(&cli));
    let cli_j = json(&cli);

    let temp_env = archive_tmp.path.to_str().unwrap().to_string();
    let mut m = Mcp::start_with_env(&root.path, &[("VIBELINT_ARCHIVE_TEMP_DIR", &temp_env)]);
    m.handshake();

    let r1 = m.call_tool("vibelint_readiness", json!({"path": "project"}));
    assert!(!is_error(&r1), "{}", text(&r1));
    let s1 = structured(&r1).clone();
    let report_id = s1["report_id"].as_str().unwrap().to_string();
    assert!(
        report_id.starts_with("RDY-") && report_id.len() == 20,
        "{report_id}"
    );
    assert_eq!(s1["tool"], "vibelint_readiness");
    assert_eq!(s1["root"], ".");
    assert_eq!(s1["path"], "project");
    assert_eq!(s1["target"], cli_j["target"]);
    assert_eq!(s1["score"], cli_j["score"]);
    assert_eq!(s1["status"], cli_j["status"]);
    assert_eq!(s1["status"], "blocked");
    assert_eq!(s1["checks"], cli_j["checks"]);
    assert_eq!(s1["findings"], cli_j["findings"]);
    assert_eq!(s1["health_score"], cli_j["health_score"]);
    assert_eq!(
        s1["coverage_gaps"].as_u64().unwrap(),
        cli_j
            .get("coverage_gaps")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
    );
    assert!(s1["advisory_database"].is_null());
    assert!(s1["exceptions"].is_null());
    assert_eq!(s1["cache"]["hit"], false);
    assert_eq!(s1["cache"]["stored"], true);
    assert_eq!(s1["cache"]["entries"], 1);
    assert_eq!(s1["cache"]["max_entries"], 4);
    assert_eq!(s1["cache"]["max_bytes"], 32 * 1024 * 1024);
    assert!(!s1["cache"]["content_stamp"].as_str().unwrap().is_empty());
    assert!(s1["notes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().contains("untrusted")));
    let t1 = text(&r1);
    assert!(t1.contains("VibeLint readiness"), "{t1}");
    assert!(t1.contains(&report_id), "{t1}");
    assert!(t1.contains("untrusted data"), "{t1}");
    assert!(!t1.contains(&token), "readiness text leaked the secret");
    assert!(!serde_json::to_string(&s1).unwrap().contains(&token));

    let r2 = m.call_tool("vibelint_readiness", json!({"path": "project"}));
    let s2 = structured(&r2);
    assert_eq!(s2["report_id"], report_id.as_str());
    assert_eq!(s2["cache"]["hit"], true);
    assert_eq!(s2["cache"]["entries"], 1);
    assert_eq!(s2["findings"], s1["findings"]);
    let refreshed = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "refresh": true}),
    );
    let sr = structured(&refreshed);
    assert_eq!(sr["cache"]["hit"], false);
    assert_eq!(sr["report_id"], report_id.as_str());
    assert_eq!(sr["cache"]["entries"], 1);

    // Time-boxed exceptions waive the non-secret findings; the high-confidence
    // secret stays active and the report remains blocked.
    let findings = s1["findings"].as_array().unwrap();
    let env_fp = findings.iter().find(|f| f["kind"] == "env").unwrap()["fingerprint"]
        .as_str()
        .unwrap();
    let artifact_fp = findings.iter().find(|f| f["kind"] == "artifact").unwrap()["fingerprint"]
        .as_str()
        .unwrap();
    let exceptions = json!({
        "schema_version": "1.0",
        "exceptions": [
            {"fingerprint": env_fp, "reason": "mcp triage", "expires": "2099-12-31"},
            {"fingerprint": artifact_fp, "reason": "mcp triage", "expires": "2099-12-31"}
        ]
    });
    root.write(
        "project/exceptions.json",
        &(serde_json::to_string_pretty(&exceptions).unwrap() + "\n"),
    );
    let r3 = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "exceptions": "project/exceptions.json"}),
    );
    assert!(!is_error(&r3), "{}", text(&r3));
    let s3 = structured(&r3).clone();
    assert_ne!(s3["report_id"], report_id.as_str());
    assert_eq!(s3["cache"]["hit"], false);
    assert_eq!(s3["status"], "blocked");
    assert!(s3["score"].as_u64().unwrap() > s1["score"].as_u64().unwrap());
    let ex = &s3["exceptions"];
    assert_eq!(ex["total"], 2);
    assert_eq!(ex["valid"], 2);
    assert_eq!(ex["expired"], 0);
    assert_eq!(ex["waived"], 2);
    assert_eq!(ex["reactivated"], 0);
    assert_eq!(ex["unmatched"], 0);
    let waived_findings = s3["findings"].as_array().unwrap();
    let secret = waived_findings
        .iter()
        .find(|f| f["kind"] == "secret")
        .unwrap();
    assert!(secret.get("status").is_none());
    assert!(secret.get("exception").is_none());
    for kind in ["env", "artifact"] {
        let f = waived_findings.iter().find(|f| f["kind"] == kind).unwrap();
        assert_eq!(f["status"], "waived", "{kind}");
        assert_eq!(f["exception"]["reason"], "mcp triage");
        assert_eq!(f["exception"]["expires"], "2099-12-31");
        assert_eq!(f["exception"]["expired"], false);
    }
    let release_check = s3["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "release_files")
        .unwrap();
    assert_eq!(release_check["status"], "pass");
    let t3 = text(&r3);
    assert!(t3.contains("mcp triage"), "{t3}");
    assert!(
        !t3.contains(&token),
        "waived readiness text leaked the secret"
    );
    assert!(!serde_json::to_string(&s3).unwrap().contains(&token));

    let r4 = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "exceptions": "project/exceptions.json"}),
    );
    assert_eq!(structured(&r4)["cache"]["hit"], true);
    assert_eq!(structured(&r4)["report_id"], s3["report_id"]);

    // Invalid advisory and exception inputs are tool errors with sanitized paths.
    root.write("bad-exceptions.json", "{not json");
    let folder_name = root
        .path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let e = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "exceptions": "bad-exceptions.json"}),
    );
    let msg = assert_tool_error(&e, "invalid-exceptions");
    assert!(msg.contains("invalid exception file"), "{msg}");
    assert!(!msg.contains(&folder_name), "root path leaked: {msg}");
    assert!(
        !e["structuredContent"]["error"]["message"]
            .as_str()
            .unwrap()
            .contains(&folder_name),
        "root path leaked into structured error"
    );
    let e = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "exceptions": "project"}),
    );
    assert_tool_error(&e, "invalid-arguments");
    let e = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "exceptions": "../outside.json"}),
    );
    assert_tool_error(&e, "path-outside-root");
    let e = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "exceptions": "missing.json"}),
    );
    assert_tool_error(&e, "path-not-found");
    let e = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "advisory_db": "project"}),
    );
    assert_tool_error(&e, "invalid-arguments");
    root.write("bad-advisory.json", "[]\n");
    let e = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "advisory_db": "bad-advisory.json"}),
    );
    let msg = assert_tool_error(&e, "readiness-error");
    assert!(
        msg.contains("advisory database must be a JSON object"),
        "{msg}"
    );
    assert!(!msg.contains(&folder_name), "root path leaked: {msg}");
    root.write("broken-advisory.json", "{not json");
    let e = m.call_tool(
        "vibelint_readiness",
        json!({"path": "project", "advisory_db": "broken-advisory.json"}),
    );
    let msg = assert_tool_error(&e, "readiness-error");
    assert!(msg.contains("invalid JSON"), "{msg}");
    assert!(!msg.contains(&folder_name), "root path leaked: {msg}");

    root.write("advisories.json", "{\"advisories\":[]}\n");
    let rad = m.call_tool(
        "vibelint_readiness",
        json!({
            "path": "project",
            "advisory_db": "advisories.json",
            "exceptions": "project/exceptions.json"
        }),
    );
    assert!(!is_error(&rad), "{}", text(&rad));
    let sad = structured(&rad);
    assert_eq!(sad["advisory_database"], "advisories.json");
    let vuln_check = sad["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "vulnerabilities")
        .unwrap();
    assert_eq!(vuln_check["status"], "pass");

    // Target confinement and argument validation.
    for (args, expect) in [
        (json!({"path": "../outside"}), "path-outside-root"),
        (json!({"path": "missing"}), "path-not-found"),
        (json!({"path": ".git"}), "path-outside-root"),
        (json!({"path": "project/README.md"}), "invalid-arguments"),
        (json!({"path": 5}), "invalid-arguments"),
        (json!({"refresh": "yes"}), "invalid-arguments"),
        (
            json!({"path": "project", "unknown": true}),
            "invalid-arguments",
        ),
    ] {
        let e = m.call_tool("vibelint_readiness", args);
        assert_tool_error(&e, expect);
    }
    assert_dir_empty(&archive_tmp.path);
    m.ping();
    let (code, stderr) = m.shutdown();
    assert_eq!(code, Some(0), "stderr: {stderr}");
}

#[test]
fn readiness_tool_handles_archives_and_cleans_temporary_workspaces() {
    let archive_tmp = TempDir::new("mcp-readiness-arch-tmp");
    let root = TempDir::new("mcp-readiness-arch");
    let zip_path = root.join("bundle.zip");
    zip_entries(
        &zip_path,
        "bundle",
        &[
            (
                "README.md",
                "# Ready demo\n\nA small project used to test release readiness through MCP.\n",
            ),
            (
                "LICENSE",
                "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software.\n",
            ),
            (".gitignore", ".env\ntarget/\n"),
            (
                "package.json",
                "{\"name\":\"ready-demo\",\"main\":\"src/main.ts\",\"dependencies\":{}}\n",
            ),
            (
                "src/main.ts",
                "import { compute } from \"./compute\";\nconsole.log(compute(2, 3));\n",
            ),
            (
                "src/compute.ts",
                "export function compute(a: number, b: number) {\n  const total = a * 3 + b;\n  return total > 10 ? total : total + 1;\n}\n",
            ),
            (
                "tests/compute.test.ts",
                "import { compute } from \"../src/compute\";\nconsole.log(compute(1, 2));\n",
            ),
            (
                "report.html",
                "<html><body>generated report</body></html>\n",
            ),
        ],
    );

    let cli = run_in(
        &root.path,
        &["readiness", "bundle.zip", "--format", "json"],
        &[],
    );
    assert_ne!(code(&cli), 2, "stderr: {}", stderr(&cli));
    let cli_j = json(&cli);

    let temp_env = archive_tmp.path.to_str().unwrap().to_string();
    let mut m = Mcp::start_with_env(&root.path, &[("VIBELINT_ARCHIVE_TEMP_DIR", &temp_env)]);
    m.handshake();
    let r1 = m.call_tool("vibelint_readiness", json!({"path": "bundle.zip"}));
    assert!(!is_error(&r1), "{}", text(&r1));
    let s1 = structured(&r1).clone();
    let report_id = s1["report_id"].as_str().unwrap().to_string();
    assert!(report_id.starts_with("RDY-"));
    assert_eq!(s1["path"], "bundle.zip");
    assert_eq!(s1["target"], "bundle.zip");
    assert_eq!(s1["score"], cli_j["score"]);
    assert_eq!(s1["status"], cli_j["status"]);
    assert_eq!(s1["checks"], cli_j["checks"]);
    assert_eq!(s1["findings"], cli_j["findings"]);
    assert!(s1["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["kind"] == "artifact" && f["path"] == "report.html"));
    let raw_json = serde_json::to_string(&s1).unwrap();
    assert!(!raw_json.contains("vibelint-archive-"), "{raw_json}");
    assert!(!text(&r1).contains("vibelint-archive-"));
    assert_dir_empty(&archive_tmp.path);

    // Cache hit still extracts for the content stamp and must clean up again.
    let r2 = m.call_tool("vibelint_readiness", json!({"path": "bundle.zip"}));
    assert_eq!(structured(&r2)["report_id"], report_id.as_str());
    assert_eq!(structured(&r2)["cache"]["hit"], true);
    assert_dir_empty(&archive_tmp.path);

    // A broken archive is rejected without leaving a workspace behind.
    root.write_bytes("broken.zip", b"PK\x03\x04not a real archive payload");
    let e = m.call_tool("vibelint_readiness", json!({"path": "broken.zip"}));
    assert!(is_error(&e), "{}", text(&e));
    assert_dir_empty(&archive_tmp.path);
    m.ping();
    let (code, stderr) = m.shutdown();
    assert_eq!(code, Some(0), "stderr: {stderr}");
}

#[test]
fn readiness_cache_is_bounded_and_separate_from_code_reports() {
    let root = TempDir::new("mcp-readiness-cache");
    for i in 1..=5 {
        root.write(&format!("r{i}/a.py"), "def run():\n    return 1\n");
    }
    let mut m = Mcp::start(&root.path);
    m.handshake();

    let scan1 = m.call_tool("vibelint_scan", json!({"path": "r1"}));
    assert!(!is_error(&scan1), "{}", text(&scan1));
    let scan_id = structured(&scan1)["report_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(structured(&scan1)["cache"]["entries"], 1);

    let mut ids = Vec::new();
    for i in 1..=5 {
        let r = m.call_tool("vibelint_readiness", json!({"path": format!("r{i}")}));
        assert!(!is_error(&r), "{}", text(&r));
        let s = structured(&r);
        let id = s["report_id"].as_str().unwrap().to_string();
        assert!(id.starts_with("RDY-"), "{id}");
        assert_eq!(s["root"], ".");
        assert_eq!(s["path"], format!("r{i}"));
        assert_eq!(s["cache"]["hit"], false);
        assert_eq!(s["cache"]["entries"], i.min(4));
        assert_eq!(s["cache"]["max_entries"], 4);
        assert_eq!(s["cache"]["max_bytes"], 32 * 1024 * 1024);
        ids.push(id);
    }

    // The oldest readiness entry was evicted; a recomputation returns the same
    // report_id and keeps the cache at its four-entry cap.
    let again1 = m.call_tool("vibelint_readiness", json!({"path": "r1"}));
    let s1 = structured(&again1);
    assert_eq!(s1["cache"]["hit"], false);
    assert_eq!(s1["report_id"], ids[0].as_str());
    assert_eq!(s1["cache"]["entries"], 4);

    // A more recent entry is still cached; refresh re-runs without a new ID.
    let again5 = m.call_tool("vibelint_readiness", json!({"path": "r5"}));
    assert_eq!(structured(&again5)["cache"]["hit"], true);
    assert_eq!(structured(&again5)["report_id"], ids[4].as_str());
    let refresh5 = m.call_tool("vibelint_readiness", json!({"path": "r5", "refresh": true}));
    let sr5 = structured(&refresh5);
    assert_eq!(sr5["cache"]["hit"], false);
    assert_eq!(sr5["report_id"], ids[4].as_str());
    assert_eq!(sr5["cache"]["entries"], 4);

    // Readiness entries never touch the code-report cache.
    let scan2 = m.call_tool("vibelint_scan", json!({"path": "r1"}));
    let ss2 = structured(&scan2);
    assert_eq!(ss2["report_id"], scan_id.as_str());
    assert_eq!(ss2["cache"]["hit"], true);
    assert_eq!(ss2["cache"]["entries"], 1);
    assert_eq!(ss2["cache"]["max_entries"], 4);
    assert_eq!(ss2["cache"]["max_bytes"], 32 * 1024 * 1024);

    let e = m.call_tool("vibelint_readiness", json!({"path": "nope"}));
    assert_tool_error(&e, "path-not-found");
    let after_error = m.call_tool("vibelint_readiness", json!({"path": "r5"}));
    assert_eq!(structured(&after_error)["cache"]["hit"], true);
    m.ping();
    let (code, stderr) = m.shutdown();
    assert_eq!(code, Some(0), "stderr: {stderr}");
}

fn complex_fn(name: &str) -> String {
    let mut s =
        format!("export function {name}(x: number, y: number) {{\n  let total = x * 3 + y;\n");
    for i in 1..=11 {
        s.push_str(&format!("  if (total > {i}) {{ total += {i}; }}\n"));
    }
    s.push_str("  return total;\n}\n");
    s
}

fn write_compare_snapshot(root: &TempDir, dir: &str, current: bool) {
    root.write(
        &format!("{dir}/package.json"),
        "{\"name\":\"compare-mcp\",\"main\":\"src/main.ts\"}\n",
    );
    root.write(
        &format!("{dir}/vibelint.toml"),
        "entries = [\"src/main.ts\"]\n",
    );
    let main_ts = if current {
        "import { workA } from \"./complex\";\nconsole.log(workA(2, 3));\n"
    } else {
        "import { workA, workB } from \"./complex\";\nconsole.log(workA(2, 3), workB(2, 3));\n"
    };
    root.write(&format!("{dir}/src/main.ts"), main_ts);
    let complex = if current {
        complex_fn("workA")
    } else {
        format!("{}{}", complex_fn("workA"), complex_fn("workB"))
    };
    root.write(&format!("{dir}/src/complex.ts"), &complex);
    if current {
        root.write(
            &format!("{dir}/src/extra.ts"),
            "export function extraUnused() { return 9; }\n",
        );
    } else {
        root.write(
            &format!("{dir}/src/removed.ts"),
            "export const removed = 1;\n",
        );
    }
}

#[test]
fn compare_tool_matches_cli_caches_filters_and_serves_get_finding() {
    let root = TempDir::new("mcp-compare");
    write_compare_snapshot(&root, "before", false);
    write_compare_snapshot(&root, "after", true);
    copy_dir(&root.path.join("after"), &root.path.join("after-bad"));
    root.write("after-bad/vibelint.toml", "not_a_key = 1\n");

    let cli = run_in(
        &root.path,
        &[
            "compare",
            "before",
            "after",
            "--format",
            "json",
            "--no-cache",
        ],
        &[],
    );
    assert_eq!(code(&cli), 0, "stderr: {}", stderr(&cli));
    let cli_j = json(&cli);
    let cli_findings = cli_j["findings"].as_array().unwrap();
    assert!(cli_findings.len() >= 4, "{}", pretty(&cli_j["summary"]));
    assert!(cli_j["summary"]["introduced"].as_u64().unwrap() >= 1);
    assert!(cli_j["summary"]["resolved"].as_u64().unwrap() >= 1);
    assert!(cli_j["summary"]["existing"].as_u64().unwrap() >= 1);

    let mut m = Mcp::start(&root.path);
    m.handshake();
    let r1 = m.call_tool(
        "vibelint_compare",
        json!({"base": "before", "current": "after", "page_size": 100}),
    );
    assert!(!is_error(&r1), "{}", text(&r1));
    let s1 = structured(&r1).clone();
    let report_id = s1["report_id"].as_str().unwrap().to_string();
    assert!(
        report_id.starts_with("RPT-") && report_id.len() == 20,
        "{report_id}"
    );
    assert_eq!(s1["tool"], "vibelint_compare");
    assert_eq!(s1["mode"], "compare");
    assert_eq!(s1["root"], ".");
    assert_eq!(s1["path"], "before -> after");
    assert_eq!(s1["findings"], cli_j["findings"]);
    assert_eq!(s1["summary"], cli_j["summary"]);
    assert_eq!(s1["comparison"], cli_j["comparison"]);
    assert_eq!(s1["totals"]["findings_in_report"], cli_findings.len());
    assert_eq!(s1["totals"]["matched"], cli_findings.len());
    assert_eq!(s1["totals"]["returned"], cli_findings.len());
    assert_eq!(s1["page"], 1);
    assert_eq!(s1["page_size"], 100);
    assert_eq!(s1["next_page"], Value::Null);
    assert_eq!(s1["truncated"], false);
    assert_eq!(s1["cache"]["hit"], false);
    assert_eq!(s1["cache"]["stored"], true);
    assert_eq!(s1["cache"]["entries"], 1);
    assert_eq!(s1["cache"]["max_entries"], 4);
    assert_eq!(s1["cache"]["max_bytes"], 32 * 1024 * 1024);
    let cmp = &s1["comparison"];
    assert!(cmp["new_findings"].as_u64().unwrap() >= 1);
    assert!(cmp["fixed_findings"].as_u64().unwrap() >= 1);
    assert!(cmp["remaining_findings"].as_u64().unwrap() >= 1);
    assert_eq!(cmp["added_files"], 1);
    assert_eq!(cmp["removed_files"], 1);
    assert!(cmp["changed_files"].as_u64().unwrap() >= 1);
    assert_eq!(cmp["added_paths"], json!(["src/extra.ts"]));
    assert_eq!(cmp["removed_paths"], json!(["src/removed.ts"]));
    assert!(pretty(&cmp["changed_paths"]).contains("src/complex.ts"));
    let statuses: std::collections::BTreeSet<&str> = cli_findings
        .iter()
        .filter_map(|f| f["status"].as_str())
        .collect();
    for status in ["introduced", "existing", "resolved"] {
        assert!(statuses.contains(status), "missing {status}: {statuses:?}");
    }
    let t1 = text(&r1);
    assert!(t1.contains("VibeLint compare"), "{t1}");
    assert!(t1.contains(&report_id), "{t1}");
    assert!(t1.contains("before -> after"), "{t1}");
    assert!(t1.contains("untrusted data"), "{t1}");
    assert!(s1["notes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().contains("untrusted")));

    // Same arguments hit the cache and keep the same report_id.
    let r2 = m.call_tool(
        "vibelint_compare",
        json!({"base": "before", "current": "after", "page_size": 100}),
    );
    let s2 = structured(&r2);
    assert_eq!(s2["report_id"], report_id.as_str());
    assert_eq!(s2["cache"]["hit"], true);
    assert_eq!(s2["findings"], s1["findings"]);

    // Pagination applies to the cached report without changing its ID.
    let total = cli_findings.len();
    let pages = total.div_ceil(2);
    let p1 = m.call_tool(
        "vibelint_compare",
        json!({"base": "before", "current": "after", "page": 1, "page_size": 2}),
    );
    let sp1 = structured(&p1);
    assert_eq!(sp1["report_id"], report_id.as_str());
    assert_eq!(sp1["cache"]["hit"], true);
    assert_eq!(sp1["findings"], json!(cli_findings[..2].to_vec()));
    assert_eq!(sp1["pages"], pages);
    assert_eq!(sp1["next_page"], 2);
    assert_eq!(sp1["prev_page"], Value::Null);
    assert_eq!(sp1["truncated"], true);
    let p2 = m.call_tool(
        "vibelint_compare",
        json!({"base": "before", "current": "after", "page": 2, "page_size": 2}),
    );
    let sp2 = structured(&p2);
    assert_eq!(sp2["report_id"], report_id.as_str());
    assert_eq!(sp2["findings"], json!(cli_findings[2..4].to_vec()));
    assert_eq!(sp2["next_page"], 3);
    assert_eq!(sp2["prev_page"], 1);

    // Filters are applied after the cached report is selected.
    let intro = m.call_tool(
        "vibelint_compare",
        json!({
            "base": "before",
            "current": "after",
            "status": ["introduced"],
            "page_size": 100
        }),
    );
    let si = structured(&intro);
    assert_eq!(si["report_id"], report_id.as_str());
    assert_eq!(si["cache"]["hit"], true);
    assert_eq!(
        si["findings"].as_array().unwrap().len() as u64,
        s1["summary"]["introduced"].as_u64().unwrap()
    );
    assert!(si["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["status"] == "introduced"));
    let dead = m.call_tool(
        "vibelint_compare",
        json!({
            "base": "before",
            "current": "after",
            "category": ["dead"],
            "page_size": 100
        }),
    );
    let sd = structured(&dead);
    assert_eq!(sd["report_id"], report_id.as_str());
    assert!(!sd["findings"].as_array().unwrap().is_empty());
    assert!(sd["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["category"] == "dead"));
    assert!(sd["notes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().contains("Filters are applied")));

    // get_finding resolves findings from compare reports in the shared cache.
    let introduced = cli_findings
        .iter()
        .find(|f| f["status"] == "introduced")
        .unwrap();
    let introduced_id = introduced["id"].as_str().unwrap();
    let gf = m.call_tool(
        "vibelint_get_finding",
        json!({"report_id": report_id, "finding_id": introduced_id}),
    );
    assert!(!is_error(&gf), "{}", text(&gf));
    let gs = structured(&gf);
    assert_eq!(gs["report_id"], report_id.as_str());
    assert_eq!(gs["finding_id"], introduced_id);
    assert_eq!(gs["mode"], "compare");
    assert_eq!(gs["finding"], *introduced);
    assert_eq!(gs["rule"]["rule_id"], introduced["rule_id"]);

    // only changes the report (and therefore its report_id); refresh re-runs.
    let only = m.call_tool(
        "vibelint_compare",
        json!({
            "base": "before",
            "current": "after",
            "only": ["dead"],
            "page_size": 100
        }),
    );
    let so = structured(&only);
    assert_eq!(so["cache"]["hit"], false);
    assert_ne!(so["report_id"], report_id.as_str());
    assert!(!so["findings"].as_array().unwrap().is_empty());
    assert!(so["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["category"] == "dead"));
    let refresh = m.call_tool(
        "vibelint_compare",
        json!({
            "base": "before",
            "current": "after",
            "page_size": 100,
            "refresh": true
        }),
    );
    let sr = structured(&refresh);
    assert_eq!(sr["report_id"], report_id.as_str());
    assert_eq!(sr["cache"]["hit"], false);

    // Any content change invalidates the cached comparison.
    root.write(
        "after/src/extra.ts",
        "export function extraUnused() {\n  return 10;\n}\n",
    );
    let changed = m.call_tool(
        "vibelint_compare",
        json!({"base": "before", "current": "after", "page_size": 100}),
    );
    let sc = structured(&changed);
    assert!(!is_error(&changed), "{}", text(&changed));
    assert_eq!(sc["cache"]["hit"], false);
    assert_ne!(sc["report_id"], report_id.as_str());
    assert!(sc["summary"]["introduced"].as_u64().unwrap() >= 1);

    // Required arguments, types, confinement, invalid config and unknown keys.
    let invalid_cases: Vec<(Value, &str)> = vec![
        (json!({"current": "after"}), "invalid-arguments"),
        (json!({"base": "before"}), "invalid-arguments"),
        (json!({}), "invalid-arguments"),
        (json!({"base": 5, "current": "after"}), "invalid-arguments"),
        (json!({"base": "before", "current": 5}), "invalid-arguments"),
        (json!({"base": "", "current": "after"}), "invalid-arguments"),
        (
            json!({"base": "before", "current": "after", "path": "."}),
            "invalid-arguments",
        ),
        (
            json!({"base": "before", "current": "after", "page": 0}),
            "invalid-arguments",
        ),
        (
            json!({"base": "before", "current": "after", "page_size": 101}),
            "invalid-arguments",
        ),
        (
            json!({"base": "before", "current": "after", "status": ["nope"]}),
            "invalid-arguments",
        ),
        (
            json!({"base": "../outside", "current": "after"}),
            "path-outside-root",
        ),
        (
            json!({"base": "before", "current": "../outside"}),
            "path-outside-root",
        ),
        (
            json!({"base": ".git", "current": "after"}),
            "path-outside-root",
        ),
        (
            json!({"base": "before/package.json", "current": "after"}),
            "invalid-arguments",
        ),
        (
            json!({"base": "before", "current": "before/package.json"}),
            "invalid-arguments",
        ),
        (
            json!({"base": "before", "current": "missing"}),
            "path-not-found",
        ),
        (
            json!({"base": "before", "current": "after-bad"}),
            "invalid-config",
        ),
    ];
    for (args, expect) in invalid_cases {
        let e = m.call_tool("vibelint_compare", args.clone());
        assert_tool_error(&e, expect);
    }
    m.ping();
    let (code, stderr) = m.shutdown();
    assert_eq!(code, Some(0), "stderr: {stderr}");
}

#[test]
fn compare_tool_handles_archives_and_cleans_workspaces_on_success_and_error() {
    let archive_tmp = TempDir::new("mcp-compare-arch-tmp");
    let root = TempDir::new("mcp-compare-arch");
    write_compare_snapshot(&root, "before", false);
    write_compare_snapshot(&root, "after", true);
    let base_zip = root.path.join("before.zip");
    let current_zip = root.path.join("after.zip");
    zip_folder_named(&root.path.join("before"), &base_zip, "Snapshot");
    zip_folder_named(&root.path.join("after"), &current_zip, "Snapshot");
    root.write_bytes("bad.rar", b"Rar!\x1a\x07\x00padding");
    root.write_bytes("broken.zip", b"PK\x03\x04not a real archive payload");

    let temp_env = archive_tmp.path.to_str().unwrap().to_string();
    let mut m = Mcp::start_with_env(&root.path, &[("VIBELINT_ARCHIVE_TEMP_DIR", &temp_env)]);
    m.handshake();

    let folder = m.call_tool(
        "vibelint_compare",
        json!({"base": "before", "current": "after", "page_size": 100}),
    );
    assert!(!is_error(&folder), "{}", text(&folder));
    let f = structured(&folder).clone();
    assert_dir_empty(&archive_tmp.path);

    let zipped = m.call_tool(
        "vibelint_compare",
        json!({"base": "before.zip", "current": "after.zip", "page_size": 100}),
    );
    assert!(!is_error(&zipped), "{}", text(&zipped));
    let z = structured(&zipped).clone();
    let z_id = z["report_id"].as_str().unwrap().to_string();
    assert_eq!(z["path"], "before.zip -> after.zip");
    assert_eq!(z["findings"], f["findings"]);
    assert_eq!(z["summary"], f["summary"]);
    assert_eq!(
        z["comparison"]["new_findings"],
        f["comparison"]["new_findings"]
    );
    assert_eq!(
        z["comparison"]["fixed_findings"],
        f["comparison"]["fixed_findings"]
    );
    assert_eq!(
        z["comparison"]["remaining_findings"],
        f["comparison"]["remaining_findings"]
    );
    assert_eq!(
        z["comparison"]["added_files"],
        f["comparison"]["added_files"]
    );
    assert_eq!(
        z["comparison"]["removed_files"],
        f["comparison"]["removed_files"]
    );
    assert_eq!(
        z["comparison"]["changed_files"],
        f["comparison"]["changed_files"]
    );
    assert_eq!(
        z["comparison"]["added_paths"],
        f["comparison"]["added_paths"]
    );
    assert_eq!(
        z["comparison"]["removed_paths"],
        f["comparison"]["removed_paths"]
    );
    assert_eq!(
        z["comparison"]["changed_paths"],
        f["comparison"]["changed_paths"]
    );
    assert_eq!(z["comparison"]["base_label"], "before.zip");
    assert_eq!(z["comparison"]["current_label"], "after.zip");
    let raw = serde_json::to_string(&z).unwrap();
    assert!(!raw.contains("vibelint-archive-"), "{raw}");
    assert!(!text(&zipped).contains("vibelint-archive-"));
    assert_dir_empty(&archive_tmp.path);

    // Cache hit still extracts both sides for the content stamp, then cleans up.
    let zipped2 = m.call_tool(
        "vibelint_compare",
        json!({"base": "before.zip", "current": "after.zip", "page_size": 100}),
    );
    assert_eq!(structured(&zipped2)["report_id"], z_id.as_str());
    assert_eq!(structured(&zipped2)["cache"]["hit"], true);
    assert_dir_empty(&archive_tmp.path);

    // If the second archive fails after the first was extracted, the first
    // workspace is still removed.
    let bad = m.call_tool(
        "vibelint_compare",
        json!({"base": "before.zip", "current": "bad.rar"}),
    );
    assert_tool_error(&bad, "unsupported-archive");
    assert_dir_empty(&archive_tmp.path);
    let broken = m.call_tool(
        "vibelint_compare",
        json!({"base": "before.zip", "current": "broken.zip"}),
    );
    let e = m.call_tool(
        "vibelint_compare",
        json!({"base": "broken.zip", "current": "after.zip"}),
    );
    assert!(is_error(&broken), "{}", text(&broken));
    assert!(is_error(&e), "{}", text(&e));
    assert_dir_empty(&archive_tmp.path);

    // An archive cannot be mixed with a regular non-archive file.
    let file_mix = m.call_tool(
        "vibelint_compare",
        json!({"base": "before.zip", "current": "before/package.json"}),
    );
    assert_tool_error(&file_mix, "invalid-arguments");
    assert_dir_empty(&archive_tmp.path);

    m.ping();
    let (code, stderr) = m.shutdown();
    assert_eq!(code, Some(0), "stderr: {stderr}");
}

#[test]
fn cache_tracks_discovery_failures() {
    let root = TempDir::new("cache-coverage");
    root.write("small.py", "x = 1");
    let mut m = Mcp::start(&root.path);
    m.handshake();
    let first = m.call_tool("vibelint_scan", json!({"path":"."}));
    root.write("large.py", &" ".repeat(3_000_000));
    let second = m.call_tool("vibelint_scan", json!({"path":"."}));
    assert_ne!(
        structured(&first)["report_id"],
        structured(&second)["report_id"]
    );
    assert_eq!(structured(&second)["coverage"]["failed"], 1);
}
