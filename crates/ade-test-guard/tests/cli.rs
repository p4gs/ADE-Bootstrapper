//! End-to-end runs of the `ade-test-guard` binary and library entry points.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use ade_test_guard::cli::{render_json, render_text, run};
use ade_test_guard::sources::{read_dir, read_git};
use ade_test_guard::{compare, Content};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A fresh empty directory, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("ade-test-guard-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn git(repo: &Path, args: &[&str]) {
    let st = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        st.status.success(),
        "{}",
        String::from_utf8_lossy(&st.stderr)
    );
}

fn run_args(args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

const BASE: &str = "#[test]\nfn a() { assert_eq!(f(), 1); }\n#[test]\nfn b() {}\n";
const HEAD: &str = "#[test]\nfn a() { assert!(f() > 0); }\n";

#[test]
fn binary_compares_two_directories() {
    let t = TempDir::new();
    write(&t.0, "base/tests/x.rs", BASE);
    write(&t.0, "head/tests/x.rs", HEAD);
    write(&t.0, "base/target/skip.rs", "not rust {");
    write(&t.0, "base/notes.txt", "ignored");
    let out = Command::new(env!("CARGO_BIN_EXE_ade-test-guard"))
        .arg("--base-dir")
        .arg(t.0.join("base"))
        .arg("--head-dir")
        .arg(t.0.join("head"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        text,
        "Rust test check (report only: nothing is blocked)\n\
         Result: flagged (2 flagged, 0 not checked; 1 changed Rust files read, 2 base tests compared)\n  \
         FLAG deleted       tests/x.rs::b: removed (base line 4); no test with the same name or body is in head\n  \
         FLAG weakened      tests/x.rs::a: assert loosened: `assert_eq!(f(),1)` -> `assert!(f()>0)`\n"
    );
}

#[test]
fn git_mode_compares_merge_base_with_head() {
    let t = TempDir::new();
    let repo = &t.0;
    git(repo, &["init", "-q", "-b", "main"]);
    write(
        repo,
        "src/lib.rs",
        "#[cfg(test)]\nmod tests {\n#[test]\nfn keep() { assert!(true); }\n}\n",
    );
    write(repo, "tests/x.rs", BASE);
    write(repo, "tests/same.rs", "#[test] fn s() {}\n");
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", "base"]);
    git(repo, &["checkout", "-q", "-b", "pr"]);
    write(repo, "tests/x.rs", HEAD);
    write(
        repo,
        "src/lib.rs",
        "#[cfg(test)]\nmod tests {\n#[test]\nfn keep() { assert!(true); }\n",
    );
    git(repo, &["commit", "-q", "-am", "head"]);
    // A later commit on main is not part of the PR and must not show up.
    git(repo, &["checkout", "-q", "main"]);
    write(repo, "tests/main_only.rs", "#[test] fn m() {}\n");
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", "main moves on"]);

    let (base, head) = read_git(repo, "main", "pr").unwrap();
    assert_eq!(
        base.keys().collect::<Vec<_>>(),
        vec!["src/lib.rs", "tests/x.rs"]
    );
    assert_eq!(
        head.keys().collect::<Vec<_>>(),
        vec!["src/lib.rs", "tests/x.rs"]
    );

    let repo_s = repo.to_str().unwrap();
    let (code, out, err) =
        run_args(&["--repo", repo_s, "--base", "main", "--head", "pr", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "{\"result\":\"flagged\",\"report_only\":true,\"files_checked\":1,\"base_tests\":2,\
         \"findings\":[{\"kind\":\"deleted\",\"test\":\"tests/x.rs::b\",\"detail\":\"removed (base line 4); no test with the same name or body is in head\"},\
         {\"kind\":\"weakened\",\"test\":\"tests/x.rs::a\",\"detail\":\"assert loosened: `assert_eq!(f(),1)` -> `assert!(f()>0)`\"}],\
         \"not_checked\":[{\"path\":\"src/lib.rs\",\"reason\":\"head: does not parse (line 2: unclosed `{` (no matching `}`))\"}]}\n"
    );

    let (code, _, err) = run_args(&["--repo", repo_s, "--base", "no-such-branch"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("ade-test-guard: git merge-base no-such-branch HEAD failed"),
        "{err}"
    );
}

#[test]
fn text_report_says_not_checked_is_not_a_pass() {
    let mut base = ade_test_guard::FileSet::new();
    base.insert("a.rs".into(), Content::Bytes(b"#[test] fn t() {}".to_vec()));
    let mut head = ade_test_guard::FileSet::new();
    head.insert("a.rs".into(), Content::Bytes(b"#[test] fn t() {".to_vec()));
    let r = compare(&base, &head);
    let text = render_text(&r);
    assert!(
        text.contains("Result: not-checked (0 flagged, 1 not checked;"),
        "{text}"
    );
    assert!(
        text.contains("  NOT CHECKED   a.rs: head: does not parse"),
        "{text}"
    );
    assert!(text.ends_with("Files marked NOT CHECKED were not read; this is not a pass.\n"));
    assert!(render_json(&r).starts_with("{\"result\":\"not-checked\""));

    let clean = compare(&base, &base);
    assert_eq!(
        render_text(&clean),
        "Rust test check (report only: nothing is blocked)\n\
         Result: clean (0 flagged, 0 not checked; 0 changed Rust files read, 0 base tests compared)\n"
    );
}

#[test]
fn help_and_usage_errors() {
    let (code, out, _) = run_args(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("ade-test-guard: report Rust tests"));
    let (code, out, err) = run_args(&["--bogus"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.starts_with("ade-test-guard: unknown argument `--bogus`\n\nade-test-guard: report"));
    assert!(err.contains("Usage:"));
    let (code, _, err) = run_args(&[
        "--base-dir",
        "/nonexistent-ade-test-guard",
        "--head-dir",
        "/x",
    ]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("ade-test-guard: /nonexistent-ade-test-guard:"),
        "{err}"
    );
}

#[cfg(unix)]
#[test]
fn unreadable_file_is_kept_as_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    let t = TempDir::new();
    write(&t.0, "a.rs", "#[test] fn t() {}");
    let p = t.0.join("a.rs");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o000)).unwrap();
    let set = read_dir(&t.0).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o644)).unwrap();
    // Root can read anything; only assert when the read really failed.
    if let Some(Content::Unreadable(why)) = set.get("a.rs") {
        assert!(!why.is_empty());
    } else {
        assert!(matches!(set.get("a.rs"), Some(Content::Bytes(_))));
    }
}
