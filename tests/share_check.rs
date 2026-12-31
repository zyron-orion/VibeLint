//! End-to-end tests for `vibelint share`, the offline pre-share security check.

mod common;
use common::*;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::Path;

const ALPHA: &[u8] = b"Ab3dE5fG7hI9jK1lM3nO5pQ7rS9tU1vW3xY5zA2cD4eF6gH8";

/// Deterministic credential-shaped body that has no placeholder marker and no
/// ascending run of six characters.
fn body(n: usize) -> String {
    (0..n).map(|i| ALPHA[i % ALPHA.len()] as char).collect()
}

fn share_json(path: &Path) -> (std::process::Output, Value) {
    let out = run(&["share", path.to_str().unwrap(), "--format", "json"]);
    let text = stdout(&out);
    let value: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "invalid JSON: {e}\nstdout:\n{text}\nstderr:\n{}",
            stderr(&out)
        )
    });
    (out, value)
}

fn rules(v: &Value) -> Vec<String> {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap().to_string())
        .collect()
}

fn paths(v: &Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap().to_string())
        .collect()
}

fn rule_for(v: &Value, path: &str) -> Vec<String> {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["path"].as_str() == Some(path))
        .map(|f| f["rule"].as_str().unwrap().to_string())
        .collect()
}

fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zw = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zw.start_file(*name, options).unwrap();
        zw.write_all(bytes).unwrap();
    }
    zw.finish().unwrap().into_inner()
}

#[test]
fn help_documents_share_and_bad_usage_exits_two() {
    let top = stdout(&run(&["--help"]));
    assert!(top.contains("share"), "{top}");
    let help = stdout(&run(&["share", "--help"]));
    for needle in [
        "--format",
        "--output",
        "--lang",
        "--no-color",
        "text, json, markdown or html",
        "en or fa",
    ] {
        assert!(
            help.contains(needle),
            "share help must mention {needle}: {help}"
        );
    }
    let missing = run(&["share", "definitely-not-here-vibelint"]);
    assert_eq!(code(&missing), 2);
    assert!(stderr(&missing).contains("hint:"));

    let t = TempDir::new("share-usage");
    t.write("plain.txt", "hello\n");
    let file = t.join("plain.txt");
    let not_folder = run(&["share", file.to_str().unwrap()]);
    assert_eq!(code(&not_folder), 2);
    assert!(stderr(&not_folder).contains("not a folder or supported archive"));

    let bad_format = run(&["share", t.path.to_str().unwrap(), "--format", "sarif"]);
    assert_eq!(code(&bad_format), 2);
    let bad_lang = run(&["share", t.path.to_str().unwrap(), "--lang", "de"]);
    assert_eq!(code(&bad_lang), 2);
}

#[test]
fn green_folder_ignores_examples_placeholders_and_public_keys() {
    let t = TempDir::new("share-green");
    t.write(
        "README.md",
        "Set OPENAI_API_KEY=sk-your-key-here or copy .env.example.\n\
         const password = \"changeme_please_12345\";\n\
         const key = process.env.API_KEY;\n\
         DATABASE_URL=postgres://user:password@localhost:5432/app\n\
         Authorization: Bearer ${TOKEN}\n",
    );
    t.write(
        ".env.example",
        "OPENAI_API_KEY=sk-your-key-here\nDATABASE_URL=postgres://user:password@localhost/app\n",
    );
    t.write(".env.sample", "API_KEY=replace_me_with_your_key\n");
    t.write(".gitignore", ".env\nnode_modules/\n");
    t.write(
        "certs/public.pem",
        "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n",
    );
    t.write(
        "keys/id_ed25519.pub",
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIExample\n",
    );
    t.write("src/index.js", "export const answer = 42;\n");

    let (out, v) = share_json(&t.path);
    assert_eq!(code(&out), 0, "{v}");
    assert_eq!(v["light"], "green");
    assert_eq!(v["files_to_remove"].as_array().unwrap().len(), 0);
    assert_eq!(v["files_to_clean"].as_array().unwrap().len(), 0);
    assert_eq!(v["findings"].as_array().unwrap().len(), 0);
    assert_eq!(v["summary"]["findings"], 0);
    assert_eq!(v["summary"]["high"], 0);
    assert_eq!(v["summary"]["coverage_gaps"], 0);
    assert_eq!(v["summary"]["files_checked"], 7);
    assert_eq!(v["summary"]["truncated"], false);

    let text = run(&["share", t.path.to_str().unwrap(), "--no-color"]);
    assert_eq!(code(&text), 0);
    let s = stdout(&text);
    assert!(s.contains("GREEN - nothing suspicious found"), "{s}");
    assert!(
        s.contains("No keys, environment files or extra files were found"),
        "{s}"
    );
}

#[test]
fn red_folder_lists_exact_files_and_never_prints_secret_values() {
    let t = TempDir::new("share-red");
    let openai = format!("sk-proj-{}", body(32));
    let gh = format!("ghp_{}", body(36));
    let password = body(20);
    t.write(".env", &format!("OPENAI_API_KEY={openai}\n"));
    t.write(
        "app.js",
        &format!("const gh = \"{gh}\";\nconst db_password = \"{password}\";\n"),
    );
    t.write(
        "deploy/id_rsa",
        "-----BEGIN OPENSSH PRIVATE KEY-----\nbody\n",
    );
    t.write("deploy/id_rsa.pub", "ssh-ed25519 AAAA public\n");
    t.write(
        "node_modules/pkg/index.js",
        &format!("const k = \"{gh}\";\n"),
    );
    t.write("src/main.rs", "fn main() {}\n");

    let (out, v) = share_json(&t.path);
    assert_eq!(code(&out), 1);
    assert_eq!(v["light"], "red");
    assert_eq!(
        paths(&v, "files_to_remove"),
        vec![".env", "deploy/id_rsa", "node_modules/"]
    );
    assert_eq!(paths(&v, "files_to_clean"), vec![".env", "app.js"]);
    let found = rules(&v);
    for expected in [
        "env_file",
        "key_file.ssh_private",
        "secret.openai_key",
        "secret.github_token",
        "secret.generic_assignment",
        "extra.dependency_dir",
    ] {
        assert!(
            found.iter().any(|r| r == expected),
            "missing {expected}: {found:?}"
        );
    }
    assert_eq!(
        found.iter().filter(|r| *r == "secret.github_token").count(),
        1,
        "node_modules must not be scanned and the same rule must not repeat on one line"
    );
    let summary = &v["summary"];
    assert_eq!(summary["findings"], 6);
    assert_eq!(summary["high"], 4);
    assert_eq!(summary["medium"], 2);
    assert_eq!(summary["low"], 0);
    assert_eq!(summary["files_checked"], 5);
    assert_eq!(v["findings"][0]["severity"], "high");

    let json_text = stdout(&out);
    let text_out = run(&["share", t.path.to_str().unwrap(), "--no-color"]);
    assert_eq!(code(&text_out), 1);
    let text = stdout(&text_out);
    for secret in [&openai, &gh, &password] {
        assert!(!json_text.contains(secret.as_str()), "JSON leaked a secret");
        assert!(!text.contains(secret.as_str()), "text leaked a secret");
        assert!(!stderr(&out).contains(secret.as_str()));
    }
    assert!(text.contains("RED - do not share yet"), "{text}");
    assert!(
        text.contains("Remove these files and folders before sharing (3):"),
        "{text}"
    );
    assert!(text.contains(" - .env"), "{text}");
    assert!(
        text.contains("app.js:1 (secret.github_token, clean)"),
        "{text}"
    );
}

#[test]
fn yellow_when_only_extra_or_low_findings_exist() {
    let t = TempDir::new("share-yellow");
    t.write("notes.txt", "ordinary notes\n");
    t.write_bytes(".DS_Store", b"\x00\x01\x02");
    let (out, v) = share_json(&t.path);
    assert_eq!(code(&out), 0);
    assert_eq!(v["light"], "yellow");
    assert_eq!(rules(&v), vec!["extra.os_metadata"]);
    assert_eq!(paths(&v, "files_to_remove"), vec![".DS_Store"]);
    assert_eq!(v["summary"]["low"], 1);
    assert_eq!(v["summary"]["high"], 0);

    let y = TempDir::new("share-yellow-dir");
    y.write("src/lib.rs", "pub fn f() {}\n");
    fs::create_dir_all(y.join("dist/assets")).unwrap();
    y.write("dist/assets/app.js", "console.log(1);\n");
    let (out, v) = share_json(&y.path);
    assert_eq!(code(&out), 0);
    assert_eq!(v["light"], "yellow");
    assert_eq!(rules(&v), vec!["extra.build_dir"]);
    assert_eq!(paths(&v, "files_to_remove"), vec!["dist/"]);
    // Contents of dist are not visited or scanned.
    assert_eq!(v["summary"]["files_checked"], 1);
}

#[test]
fn every_secret_rule_detects_and_generic_values_need_plausibility() {
    let t = TempDir::new("share-secrets");
    let aws = format!("AKIA{}", body(16).to_uppercase());
    let azure = format!("AccountKey={}==", body(44));
    let telegram = format!("582947136:AA{}", body(33));
    let jwt = format!("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ1c2VyXzEyMyJ9.{}", body(32));
    let url = format!("postgres://admin:{}@db.internal:5432/app", body(16));
    let password = body(18);
    let lines: Vec<(&str, String, &str)> = vec![
        (
            "tokens/aws.txt",
            format!("aws_id = {aws}\n"),
            "secret.aws_access_key",
        ),
        (
            "tokens/aws-secret.txt",
            format!("aws_secret_access_key = {}\n", body(40)),
            "secret.aws_secret_access_key",
        ),
        (
            "tokens/github.txt",
            format!("ghp_{}\n", body(36)),
            "secret.github_token",
        ),
        (
            "tokens/gitlab.txt",
            format!("glpat-{}\n", body(24)),
            "secret.gitlab_token",
        ),
        (
            "tokens/openai.txt",
            format!("sk-proj-{}\n", body(32)),
            "secret.openai_key",
        ),
        (
            "tokens/stripe.txt",
            format!("sk_live_{}\n", body(24)),
            "secret.stripe_live_key",
        ),
        (
            "tokens/stripe-wh.txt",
            format!("whsec_{}\n", body(28)),
            "secret.stripe_webhook_secret",
        ),
        (
            "tokens/slack.txt",
            format!("xoxb-{}-{}\n", body(12), body(12)),
            "secret.slack_token",
        ),
        (
            "tokens/slack-hook.txt",
            format!("https://hooks.slack.com/services/{}\n", body(24)),
            "secret.slack_webhook",
        ),
        (
            "tokens/discord-hook.txt",
            format!("https://discord.com/api/webhooks/582947136/{}\n", body(28)),
            "secret.discord_webhook",
        ),
        (
            "tokens/google.txt",
            format!("AIza{}\n", body(35)),
            "secret.google_api_key",
        ),
        (
            "tokens/google-oauth.txt",
            format!("GOCSPX-{}\n", body(24)),
            "secret.google_oauth_secret",
        ),
        (
            "tokens/sendgrid.txt",
            format!("SG.{}.{}\n", body(16), body(22)),
            "secret.sendgrid_key",
        ),
        (
            "tokens/twilio.txt",
            format!("SK{}\n", hex32()),
            "secret.twilio_key",
        ),
        (
            "tokens/npm.txt",
            format!("npm_{}\n", body(36)),
            "secret.npm_token",
        ),
        (
            "tokens/pypi.txt",
            format!("pypi-{}\n", body(24)),
            "secret.pypi_token",
        ),
        (
            "tokens/hf.txt",
            format!("hf_{}\n", body(24)),
            "secret.huggingface_token",
        ),
        (
            "tokens/do.txt",
            format!("dop_v1_{}\n", hex64()),
            "secret.digitalocean_token",
        ),
        (
            "tokens/telegram.txt",
            format!("{telegram}\n"),
            "secret.telegram_bot_token",
        ),
        (
            "tokens/putty.txt",
            "PuTTY-User-Key-File-2: ssh-rsa\n".to_string(),
            "secret.putty_key",
        ),
        (
            "tokens/age.txt",
            format!("AGE-SECRET-KEY-1{}\n", body(30).to_uppercase()),
            "secret.age_key",
        ),
        (
            "tokens/azure.txt",
            format!("{azure}\n"),
            "secret.azure_account_key",
        ),
        (
            "tokens/registry.txt",
            format!("//registry.example.test/:_authToken={}\n", body(24)),
            "secret.registry_auth",
        ),
        (
            "tokens/password.txt",
            format!("const db_password = \"{password}\";\n"),
            "secret.generic_assignment",
        ),
        ("tokens/url.txt", format!("{url}\n"), "secret.url_password"),
        ("tokens/jwt.txt", format!("{jwt}\n"), "secret.jwt"),
        (
            "tokens/bearer.txt",
            format!("Authorization: Bearer {}\n", body(28)),
            "secret.bearer_token",
        ),
        (
            "tokens/private.txt",
            "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA\n-----END RSA PRIVATE KEY-----\n"
                .to_string(),
            "secret.private_key",
        ),
    ];
    for (path, content, _) in &lines {
        t.write(path, content);
    }
    let (out, v) = share_json(&t.path);
    assert_eq!(code(&out), 1);
    let found = rules(&v);
    for (path, _, expected) in &lines {
        let p = rule_for(&v, path);
        assert!(
            p.iter().any(|r| r == expected),
            "{path} should report {expected}, got {p:?}"
        );
    }
    // Every fixture is a real-looking token, so each one must be detected.
    for (path, _, _) in &lines {
        let n = v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["path"] == *path)
            .count();
        assert_eq!(
            n, 1,
            "{path} should have exactly one finding, found {found:?}"
        );
    }

    let safe = TempDir::new("share-safe");
    safe.write(
        "docs/safe.md",
        "api_key = \"your_api_key_here\"\n\
         db_password = \"changeme_before_use\"\n\
         const password = \"12345678901234567890\";\n\
         const password = \"abcdefghijklmnop\";\n\
         const password = \"example_value_here\";\n\
         const token = process.env.API_KEY;\n\
         OPENAI_API_KEY=sk-test-123456789012345678901234567890\n\
         TOKEN=ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n\
         TOKEN=ghp_012345678901234567890123456789012345\n\
         DATABASE_URL=postgres://user:password@localhost:5432/app\n\
         DATABASE_URL=postgres://admin:${DB_PASS}@localhost/app\n\
         Authorization: Bearer ${TOKEN}\n\
         Authorization: Bearer <your-token>\n\
         const note = \"[REDACTED]\"; api_key = \"[REDACTED_SECRET_VALUE]\";\n\
         jwt = eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c\n",
    );
    safe.write(
        "docs/refs.ts",
        "const apiKey = import.meta.env.VITE_API_KEY;\nconst secret = os.environ['SECRET_KEY'];\nconst a = env.API_TOKEN;\n",
    );
    let (out, v) = share_json(&safe.path);
    assert_eq!(code(&out), 0, "{v}");
    assert_eq!(v["light"], "green", "{v}");
    assert_eq!(v["findings"].as_array().unwrap().len(), 0, "{v}");
}

fn hex32() -> String {
    const HEX: &[u8] = b"9f3a7c1e5b8d2046a1c3e5f7092b4d68";
    HEX.iter().map(|b| *b as char).collect()
}

fn hex64() -> String {
    const HEX: &[u8] = b"9f3a7c1e5b8d2046a1c3e5f7092b4d68e0f2a4c6b8d1e3f507192b4d6f8a0c2e";
    HEX.iter().map(|b| *b as char).collect()
}

#[test]
fn env_file_variants_and_templates() {
    let t = TempDir::new("share-env");
    for dir in ["", "api", "web", "worker"] {
        if !dir.is_empty() {
            fs::create_dir_all(t.join(dir)).unwrap();
        }
    }
    for rel in [
        ".env",
        "api/.env.local",
        "web/.env.production",
        "worker/.env.test",
        ".envrc",
    ] {
        t.write(rel, "PLAIN=value\n");
    }
    for rel in [
        ".env.example",
        ".env.sample",
        ".env.template",
        ".env.dist",
        ".env.defaults",
        "api/.env.example.local",
    ] {
        t.write(rel, "PLAIN=value\n");
    }
    let (out, v) = share_json(&t.path);
    assert_eq!(code(&out), 1);
    assert_eq!(
        paths(&v, "files_to_remove"),
        vec![
            ".env",
            ".envrc",
            "api/.env.local",
            "web/.env.production",
            "worker/.env.test"
        ]
    );
    assert_eq!(rules(&v).iter().filter(|r| *r == "env_file").count(), 5);
}

#[test]
fn private_key_files_are_classified_without_duplicate_content_findings() {
    let t = TempDir::new("share-keys");
    t.write(
        "certs/server.pem",
        "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n",
    );
    t.write(
        "certs/private.pem",
        "-----BEGIN PRIVATE KEY-----\nMIIE\n-----END PRIVATE KEY-----\n",
    );
    t.write(
        "certs/encrypted.pem",
        "-----BEGIN ENCRYPTED PRIVATE KEY-----\nMIIE\n",
    );
    t.write("certs/putty.pem", "PuTTY-User-Key-File-3: ssh-rsa\n");
    t.write("keys/tls.key", "-----BEGIN PRIVATE KEY-----\nMIIE\n");
    t.write("keys/cert.p12", "binary-ish\n");
    t.write(
        "keys/age.key",
        "AGE-SECRET-KEY-1NOTAREALKEYNOTAREALKEYNOTAREALKEY00\n",
    );
    t.write(
        "keys/other.pem",
        "AGE-SECRET-KEY-1NOTAREALKEYNOTAREALKEYNOTAREALKEY00\n",
    );
    let (out, v) = share_json(&t.path);
    assert_eq!(code(&out), 1);
    assert_eq!(rule_for(&v, "certs/server.pem"), Vec::<String>::new());
    assert_eq!(rule_for(&v, "certs/private.pem"), vec!["key_file.pem"]);
    assert_eq!(rule_for(&v, "certs/encrypted.pem"), vec!["key_file.pem"]);
    assert_eq!(rule_for(&v, "certs/putty.pem"), vec!["key_file.pem"]);
    assert_eq!(rule_for(&v, "keys/tls.key"), vec!["key_file.private"]);
    assert_eq!(rule_for(&v, "keys/cert.p12"), vec!["key_file.private"]);
    assert_eq!(rule_for(&v, "keys/age.key"), vec!["key_file.private"]);
    // A non-.pem text file with an age key still gets the content rule.
    assert_eq!(rule_for(&v, "keys/other.pem"), vec!["key_file.pem"]);
    assert_eq!(
        paths(&v, "files_to_remove"),
        vec![
            "certs/encrypted.pem",
            "certs/private.pem",
            "certs/putty.pem",
            "keys/age.key",
            "keys/cert.p12",
            "keys/other.pem",
            "keys/tls.key"
        ]
    );
    assert!(
        !rules(&v).iter().any(|r| r == "secret.private_key"),
        "{:?}",
        rules(&v)
    );
}

#[test]
fn credential_file_names_are_flagged_and_registry_files_need_real_tokens() {
    let t = TempDir::new("share-credentials");
    t.write("home/.git-credentials", "https://user:pass@example.test\n");
    t.write(
        "home/.netrc",
        "machine example.test login me password secret\n",
    );
    t.write("home/.pypirc", "[pypi]\nusername = __token__\n");
    t.write("home/.aws/credentials", "[default]\n");
    t.write("home/.docker/config.json", "{}\n");
    t.write("home/.kube/config", "apiVersion: v1\n");
    t.write(
        "home/.config/gcloud/application_default_credentials.json",
        "{}\n",
    );
    t.write("home/.config/gh/hosts.yml", "github.com: {}\n");
    t.write("home/.cargo/credentials.toml", "[registry]\n");
    t.write("home/.pgpass", "localhost:5432:db:user:pass\n");
    t.write("home/.vault-token", "token-value\n");
    t.write(".npmrc", "registry=https://registry.npmjs.org/\n");
    let (out, v) = share_json(&t.path);
    assert_eq!(code(&out), 1);
    assert_eq!(
        rule_for(&v, "home/.git-credentials"),
        vec!["credential_file.git"]
    );
    assert_eq!(rule_for(&v, "home/.netrc"), vec!["credential_file.netrc"]);
    assert_eq!(rule_for(&v, "home/.pypirc"), vec!["credential_file.pypirc"]);
    for p in [
        "home/.aws/credentials",
        "home/.docker/config.json",
        "home/.kube/config",
        "home/.config/gcloud/application_default_credentials.json",
        "home/.config/gh/hosts.yml",
        "home/.cargo/credentials.toml",
        "home/.pgpass",
        "home/.vault-token",
    ] {
        assert_eq!(rule_for(&v, p), vec!["credential_file.cloud"], "{p}");
    }
    assert_eq!(rule_for(&v, ".npmrc"), Vec::<String>::new());

    let with_token = TempDir::new("share-npmrc");
    with_token.write(
        ".npmrc",
        &format!("//registry.npmjs.org/:_authToken={}\n", body(24)),
    );
    let (out, v) = share_json(&with_token.path);
    assert_eq!(code(&out), 1);
    assert_eq!(rule_for(&v, ".npmrc"), vec!["secret.registry_auth"]);
}

#[test]
fn extra_directories_and_files_are_reported_once_and_not_descended() {
    let t = TempDir::new("share-extra");
    let token = format!("ghp_{}", body(36));
    t.write("src/index.js", "export const ok = true;\n");
    t.write("package.json", "{}\n");
    for (dir, probe) in [
        ("node_modules", "extra.dependency_dir"),
        ("target", "extra.build_dir"),
        ("dist", "extra.build_dir"),
        ("build", "extra.build_dir"),
        (".venv", "extra.cache_dir"),
        (".pytest_cache", "extra.cache_dir"),
        (".git", "extra.version_control"),
        (".idea", "extra.editor_dir"),
        (".Trash", "extra.os_metadata_dir"),
    ] {
        t.write(
            &format!("{dir}/leak.txt"),
            &format!("const k = \"{token}\";\n"),
        );
        let (_, v) = share_json(&t.path);
        assert!(
            rule_for(&v, &format!("{dir}/")).iter().any(|r| r == probe),
            "{dir}/ should be {probe}, got {:?}",
            rules(&v)
        );
        assert_eq!(
            v["findings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|f| f["path"].as_str().unwrap().starts_with(&format!("{dir}/")))
                .count(),
            1,
            "{dir}/ must not be descended"
        );
    }
    let files = TempDir::new("share-extra-files");
    let expected = [
        (".DS_Store", "extra.os_metadata"),
        ("Thumbs.db", "extra.os_metadata"),
        ("desktop.ini", "extra.os_metadata"),
        ("notes.bak", "extra.temp"),
        ("draft.tmp", "extra.temp"),
        (".main.js.swp", "extra.temp"),
        ("backup~", "extra.temp"),
        ("server.log", "extra.log"),
        ("old.zip", "extra.archive"),
        ("lib.jar", "extra.archive"),
        ("data.sqlite", "extra.database"),
        ("data.sqlite-wal", "extra.database"),
    ];
    for (name, _) in &expected {
        files.write(name, "not binary\n");
    }
    files.write("keep.json", "{}\n");
    let (out, v) = share_json(&files.path);
    assert_eq!(code(&out), 0, "database review items are not high: {v}");
    assert_eq!(v["light"], "yellow");
    for (name, rule) in expected {
        assert_eq!(rule_for(&v, name), vec![rule], "{name}");
    }
    assert_eq!(rule_for(&v, "keep.json"), Vec::<String>::new());
    let remove = paths(&v, "files_to_remove");
    assert!(remove.contains(&"old.zip".to_string()));
    assert!(
        !remove.contains(&"data.sqlite".to_string()),
        "review items are not auto-removed"
    );
    let db = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "data.sqlite")
        .unwrap();
    assert_eq!(db["action"], "review");
}

#[test]
fn zip_archives_are_scanned_including_nested_archives() {
    let inner = zip_bytes(&[(".env", b"INNER=1\n"), ("readme.txt", b"inner\n")]);
    let outer = zip_bytes(&[
        (
            ".env",
            format!("OPENAI_API_KEY=sk-proj-{}\n", body(32)).as_bytes(),
        ),
        ("src/app.js", b"export const a = 1;\n"),
        ("nested/bundle.zip", &inner),
    ]);
    let t = TempDir::new("share-zip");
    let zip = t.join("release.zip");
    fs::write(&zip, outer).unwrap();
    let (out, v) = share_json(&zip);
    assert_eq!(code(&out), 1);
    assert_eq!(v["target"], "release.zip");
    assert_eq!(v["light"], "red");
    let remove = paths(&v, "files_to_remove");
    assert_eq!(
        remove,
        vec![
            ".env",
            "nested/bundle.zip",
            "nested/bundle.zip.extracted/.env"
        ]
    );
    assert!(rules(&v).iter().any(|r| r == "secret.openai_key"));
    assert!(rules(&v).iter().any(|r| r == "extra.archive"));
    assert_eq!(
        rules(&v).iter().filter(|r| *r == "env_file").count(),
        2,
        "both the outer and nested .env files must be found"
    );
    // The extracted temporary workspace and the original archive stay untouched.
    assert!(zip.exists());
    assert_eq!(fs::read_dir(&t.path).unwrap().count(), 1);

    let nested_inner = t.join("inner.zip");
    fs::write(
        &nested_inner,
        zip_bytes(&[(".env.example", b"EXAMPLE=1\n")]),
    )
    .unwrap();
    let (out, v) = share_json(&nested_inner);
    assert_eq!(code(&out), 0, "{v}");
    assert_eq!(v["light"], "green", "{v}");
}

#[test]
fn binary_files_utf16_files_and_long_lines_are_handled() {
    let t = TempDir::new("share-special");
    let token = format!("ghp_{}", body(36));
    // Opaque binary with a token after a NUL byte must not be scanned as text.
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\0".to_vec();
    png.extend_from_slice(format!("const k = \"{token}\";\n").as_bytes());
    t.write_bytes("assets/logo.png", &png);
    // Same bytes without the binary signature: NUL bytes still mark it binary.
    let mut opaque = vec![0u8; 64];
    opaque.extend_from_slice(format!("ghp_{}\n", body(36)).as_bytes());
    t.write_bytes("assets/blob.dat", &opaque);

    let (out, v) = share_json(&t.path);
    assert_eq!(code(&out), 0, "{v}");
    assert_eq!(v["light"], "green", "{v}");
    assert_eq!(v["summary"]["files_checked"], 2);
    assert_eq!(v["summary"]["files_content_scanned"], 0);
    assert_eq!(v["summary"]["bytes_scanned"], 0);

    let u = TempDir::new("share-utf16");
    let content = format!("TOKEN=sk-proj-{}\n", body(32));
    let mut le = vec![0xFF, 0xFE];
    for unit in content.encode_utf16() {
        le.extend_from_slice(&unit.to_le_bytes());
    }
    u.write_bytes("config/settings.txt", &le);
    let mut be = vec![0xFE, 0xFF];
    for unit in content.encode_utf16() {
        be.extend_from_slice(&unit.to_be_bytes());
    }
    u.write_bytes("config/settings-be.txt", &be);
    let (out, v) = share_json(&u.path);
    assert_eq!(code(&out), 1);
    assert_eq!(v["light"], "red");
    assert_eq!(
        rules(&v),
        vec!["secret.openai_key", "secret.openai_key"],
        "{v}"
    );
    assert_eq!(v["findings"][0]["path"], "config/settings-be.txt");
    assert_eq!(v["findings"][1]["path"], "config/settings.txt");

    // A token that crosses the 1 MiB streaming chunk boundary is reported once,
    // and the long line is disclosed as a manual-review warning.
    let l = TempDir::new("share-longline");
    let mut long = "a".repeat(1024 * 1024 - 11);
    long.push(' ');
    long.push_str(&token);
    long.push('\n');
    l.write("bundle.js", &long);
    let (out, v) = share_json(&l.path);
    assert_eq!(code(&out), 1, "{v}");
    let found = rules(&v);
    assert_eq!(
        found.iter().filter(|r| *r == "secret.github_token").count(),
        1,
        "{found:?}"
    );
    assert!(found.iter().any(|r| r == "warning.long_line"), "{found:?}");
    let secret = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule"] == "secret.github_token")
        .unwrap();
    assert_eq!(secret["line"], 1);
    assert_eq!(v["summary"]["coverage_gaps"], 1);
    assert_eq!(v["summary"]["truncated"], true);
}

#[cfg(windows)]
fn make_dir_link(link: &Path, target: &Path) -> bool {
    std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(unix)]
fn make_dir_link(link: &Path, target: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[test]
fn links_and_junctions_are_not_followed_and_loops_terminate() {
    let t = TempDir::new("share-links");
    t.write(
        "outside/.env",
        &format!("OPENAI_API_KEY=sk-proj-{}\n", body(32)),
    );
    t.write("project/src/main.rs", "fn main() {}\n");
    let link = t.join("project").join("linked");
    let loop_link = t.join("project").join("loop");
    assert!(
        make_dir_link(&link, &t.join("outside")),
        "could not create a directory link for the test"
    );
    assert!(
        make_dir_link(&loop_link, &t.join("project")),
        "could not create a loop link for the test"
    );
    let (out, v) = share_json(&t.join("project"));
    assert_eq!(code(&out), 0, "{v}");
    assert_eq!(v["light"], "yellow", "{v}");
    assert_eq!(v["files_to_remove"].as_array().unwrap().len(), 0);
    assert_eq!(v["files_to_clean"].as_array().unwrap().len(), 0);
    assert_eq!(v["summary"]["high"], 0);
    assert_eq!(v["summary"]["files_checked"], 1);
    let found = v["findings"].as_array().unwrap();
    assert_eq!(found.len(), 2, "{v}");
    for f in found {
        assert_eq!(f["rule"], "warning.symbolic_link", "{f}");
    }
    let link_paths: Vec<&str> = found.iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert!(
        link_paths.iter().any(|p| p.starts_with("linked")),
        "{link_paths:?}"
    );
    assert!(
        link_paths.iter().any(|p| p.starts_with("loop")),
        "{link_paths:?}"
    );
    assert!(!rules(&v).iter().any(|r| r.starts_with("secret.")));
}

#[test]
fn output_file_is_protected_and_reports_are_deterministic() {
    let t = TempDir::new("share-output");
    t.write("src/app.js", "const ok = 1;\n");
    t.write("README.md", "nothing to see\n");
    let a = run(&["share", t.path.to_str().unwrap(), "--format", "json"]);
    let b = run(&["share", t.path.to_str().unwrap(), "--format", "json"]);
    assert_eq!(stdout(&a), stdout(&b), "JSON output must be deterministic");
    let c = run(&["share", t.path.to_str().unwrap(), "--no-color"]);
    let d = run(&["share", t.path.to_str().unwrap(), "--no-color"]);
    assert_eq!(stdout(&c), stdout(&d), "text output must be deterministic");
    assert!(
        !stdout(&c).contains('\u{1b}'),
        "piped output must not contain ANSI escapes"
    );

    let target = t.join("out.json");
    fs::write(&target, "original\n").unwrap();
    let existing = run(&[
        "share",
        t.path.to_str().unwrap(),
        "--format",
        "json",
        "-o",
        target.to_str().unwrap(),
    ]);
    assert_eq!(
        code(&existing),
        2,
        "existing output must not be overwritten"
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "original\n");

    let fresh = t.join("report.html");
    let ok = run(&[
        "share",
        t.path.to_str().unwrap(),
        "--format",
        "html",
        "-o",
        fresh.to_str().unwrap(),
    ]);
    assert_eq!(code(&ok), 0, "{}", stderr(&ok));
    assert!(stdout(&ok).is_empty());
    let html = fs::read_to_string(&fresh).unwrap();
    assert!(html.contains("Content-Security-Policy"), "{html}");
    assert!(html.contains("default-src 'none'"), "{html}");
    assert!(html.contains("GREEN - nothing suspicious found"), "{html}");
    // The new report file itself is not scanned and does not change the result.
    fs::remove_file(&fresh).unwrap();

    let missing_dir = run(&[
        "share",
        t.path.to_str().unwrap(),
        "-o",
        t.join("no-such-dir").join("r.json").to_str().unwrap(),
    ]);
    assert_eq!(code(&missing_dir), 2);
    assert!(stderr(&missing_dir).contains("does not exist"));
}

#[test]
fn persian_text_markdown_and_html_are_rtl_and_escaped() {
    let t = TempDir::new("share-fa");
    let amp = t.join("a&b");
    fs::create_dir_all(&amp).unwrap();
    fs::write(amp.join(".env"), "PLAIN=1\n").unwrap();
    fs::write(amp.join("id_rsa"), "key\n").unwrap();

    let text = run(&["share", amp.to_str().unwrap(), "--no-color", "--lang", "fa"]);
    assert_eq!(code(&text), 1);
    let s = stdout(&text);
    assert!(
        s.contains("بررسی امنیتی پیش از اشتراک‌گذاری VibeLint"),
        "{s}"
    );
    assert!(s.contains("نتیجه: قرمز - هنوز به اشتراک نگذارید"), "{s}");
    assert!(
        s.contains("این فایل‌ها و پوشه‌ها را پیش از اشتراک‌گذاری حذف کنید (2):"),
        "{s}"
    );
    assert!(
        s.contains("فایل‌های بررسی‌شده: 2 فایل (2 فایل به‌صورت متنی اسکن شد), 12 بایت."),
        "{s}"
    );
    assert!(s.contains("فایل کلید خصوصی SSH"), "{s}");
    assert!(!s.contains('\u{1b}'));

    // Text and JSON are stable across both languages; JSON messages stay English.
    let json_fa = run(&[
        "share",
        amp.to_str().unwrap(),
        "--format",
        "json",
        "--lang",
        "fa",
    ]);
    let json_en = run(&[
        "share",
        amp.to_str().unwrap(),
        "--format",
        "json",
        "--lang",
        "en",
    ]);
    assert_eq!(stdout(&json_fa), stdout(&json_en));
    assert!(stdout(&json_en).contains("SSH private key file"));

    let md = run(&[
        "share",
        amp.to_str().unwrap(),
        "--format",
        "markdown",
        "--lang",
        "fa",
    ]);
    assert_eq!(
        code(&md),
        1,
        "exit code follows the red light in every format"
    );
    let m = stdout(&md);
    assert!(m.contains("# بررسی امنیتی پیش از اشتراک‌گذاری"), "{m}");
    assert!(
        m.contains("**نتیجه:** قرمز - هنوز به اشتراک نگذارید"),
        "{m}"
    );
    assert!(m.contains("## یافته‌ها (2)"), "{m}");
    assert!(m.contains("- `.env`"), "{m}");
    assert!(m.contains("- `id_rsa`"), "{m}");

    let html = run(&[
        "share",
        amp.to_str().unwrap(),
        "--format",
        "html",
        "--lang",
        "fa",
    ]);
    assert_eq!(code(&html), 1);
    let h = stdout(&html);
    assert!(h.contains("<html lang=\"fa\" dir=\"rtl\">"), "{h}");
    assert!(h.contains("Content-Security-Policy"), "{h}");
    assert!(h.contains("a&amp;b"), "target must be HTML escaped: {h}");
    assert!(h.contains("<code>.env</code>"), "{h}");
    assert!(!h.contains("a&b"), "raw ampersand must not appear: {h}");
    assert!(
        !h.contains("<script"),
        "HTML report must have no scripts: {h}"
    );
    assert!(h.contains("class=\"light red\""), "{h}");
    for landmark in [
        "<header>",
        "</header>",
        "<main>",
        "</main>",
        "<footer>",
        "</footer>",
    ] {
        assert!(h.contains(landmark), "missing landmark {landmark}: {h}");
    }
    assert!(h.contains("<caption class=\"sr-only\">"), "{h}");
    assert!(h.contains("<th scope=\"col\">"), "{h}");

    let html_en = run(&["share", amp.to_str().unwrap(), "--format", "html"]);
    let he = stdout(&html_en);
    assert!(he.contains("<html lang=\"en\" dir=\"ltr\">"), "{he}");
    assert!(he.contains("RED - do not share yet"), "{he}");
    assert!(he.contains("Remove before sharing (2)"), "{he}");
}

#[test]
fn findings_are_capped_with_an_explicit_warning() {
    let t = TempDir::new("share-cap");
    for i in 0..420 {
        t.write(&format!("files/note-{i:03}.bak"), "old\n");
    }
    let (out, v) = share_json(&t.path);
    assert_eq!(code(&out), 0, "extra temp files are not high severity: {v}");
    assert_eq!(v["light"], "yellow");
    let findings = v["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 400, "cap must be exact");
    assert_eq!(v["summary"]["findings"], 400);
    assert_eq!(v["summary"]["truncated"], true);
    assert_eq!(v["summary"]["low"], 399);
    assert_eq!(v["summary"]["medium"], 1);
    assert_eq!(v["summary"]["coverage_gaps"], 1);
    let limit = findings
        .iter()
        .find(|f| f["rule"] == "warning.findings_limit")
        .expect("the cap warning must be present");
    assert_eq!(limit["severity"], "medium");
    assert_eq!(
        limit["message"],
        "finding limit reached; remaining items were not listed"
    );
    assert_eq!(
        findings
            .iter()
            .filter(|f| f["rule"] == "warning.findings_limit")
            .count(),
        1
    );
}
