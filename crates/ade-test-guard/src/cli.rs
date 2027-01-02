//! Command line: argument parsing and the text / JSON report.

use std::io::Write;
use std::path::PathBuf;

use crate::compare::{compare, Report};
use crate::sources::{read_dir, read_git};

pub const USAGE: &str = "\
ade-test-guard: report Rust tests that a change deleted, switched off or weakened.
Report only: it never fails a build because of what it finds.

Usage:
  ade-test-guard --base <REV> [--head <REV>] [--repo <DIR>] [--json]
  ade-test-guard --base-dir <DIR> --head-dir <DIR> [--json]

  --base <REV>      Compare from the merge base of REV and the head revision.
  --head <REV>      Head revision (default: HEAD).
  --repo <DIR>      Git repository (default: current directory).
  --base-dir <DIR>  Compare two plain directory trees instead of git revisions.
  --head-dir <DIR>
  --json            Print the report as JSON.

Exit status: 0 when a report was produced (whatever it says), 2 on a usage or
read error.
";

#[derive(Debug, PartialEq, Eq)]
enum Source {
    Git {
        repo: PathBuf,
        base: String,
        head: String,
    },
    Dirs {
        base: PathBuf,
        head: PathBuf,
    },
}

#[derive(Debug, PartialEq, Eq)]
struct Options {
    source: Source,
    json: bool,
}

fn parse(args: &[String]) -> Result<Option<Options>, String> {
    let mut base = None;
    let mut head = None;
    let mut repo = None;
    let mut base_dir = None;
    let mut head_dir = None;
    let mut json = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let slot = match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--json" => {
                json = true;
                continue;
            }
            "--base" => &mut base,
            "--head" => &mut head,
            "--repo" => &mut repo,
            "--base-dir" => &mut base_dir,
            "--head-dir" => &mut head_dir,
            other => return Err(format!("unknown argument `{other}`")),
        };
        let value = it.next().ok_or(format!("`{arg}` needs a value"))?;
        *slot = Some(value.clone());
    }
    for rev in [&base, &head].into_iter().flatten() {
        if rev.starts_with('-') {
            return Err(format!("revision `{rev}` must not start with `-`"));
        }
    }
    let source = match (base, base_dir, head_dir) {
        (Some(base), None, None) => Source::Git {
            repo: PathBuf::from(repo.unwrap_or_else(|| ".".into())),
            base,
            head: head.unwrap_or_else(|| "HEAD".into()),
        },
        (None, Some(b), Some(h)) if head.is_none() && repo.is_none() => Source::Dirs {
            base: b.into(),
            head: h.into(),
        },
        _ => return Err("give either --base <REV> (git) or both --base-dir and --head-dir".into()),
    };
    Ok(Some(Options { source, json }))
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The report as JSON (stable key order, one object).
pub fn render_json(r: &Report) -> String {
    let findings: Vec<String> = r
        .findings
        .iter()
        .map(|f| {
            format!(
                "{{\"kind\":{},\"test\":{},\"detail\":{}}}",
                json_str(f.kind.as_str()),
                json_str(&f.test),
                json_str(&f.detail)
            )
        })
        .collect();
    let not_checked: Vec<String> = r
        .not_checked
        .iter()
        .map(|n| {
            format!(
                "{{\"path\":{},\"reason\":{}}}",
                json_str(&n.path),
                json_str(&n.reason)
            )
        })
        .collect();
    format!(
        "{{\"result\":{},\"report_only\":true,\"files_checked\":{},\"base_tests\":{},\"findings\":[{}],\"not_checked\":[{}]}}\n",
        json_str(r.result()),
        r.files_checked,
        r.base_tests,
        findings.join(","),
        not_checked.join(",")
    )
}

/// The report as plain text for people.
pub fn render_text(r: &Report) -> String {
    let mut out = String::new();
    out.push_str("Rust test check (report only: nothing is blocked)\n");
    out.push_str(&format!(
        "Result: {} ({} flagged, {} not checked; {} changed Rust files read, {} base tests compared)\n",
        r.result(),
        r.findings.len(),
        r.not_checked.len(),
        r.files_checked,
        r.base_tests
    ));
    for f in &r.findings {
        out.push_str(&format!(
            "  FLAG {:<13} {}: {}\n",
            f.kind.as_str(),
            f.test,
            f.detail
        ));
    }
    for n in &r.not_checked {
        out.push_str(&format!("  NOT CHECKED   {}: {}\n", n.path, n.reason));
    }
    if r.findings.is_empty() && !r.not_checked.is_empty() {
        out.push_str("Files marked NOT CHECKED were not read; this is not a pass.\n");
    }
    out
}

/// Runs the command. Returns the process exit status.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let opts = match parse(args) {
        Ok(Some(o)) => o,
        Ok(None) => {
            let _ = out.write_all(USAGE.as_bytes());
            return 0;
        }
        Err(e) => {
            let _ = writeln!(err, "ade-test-guard: {e}\n\n{USAGE}");
            return 2;
        }
    };
    let sets = match &opts.source {
        Source::Git { repo, base, head } => read_git(repo, base, head),
        Source::Dirs { base, head } => read_dir(base).and_then(|b| Ok((b, read_dir(head)?))),
    };
    let (base, head) = match sets {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(err, "ade-test-guard: {e}");
            return 2;
        }
    };
    let report = compare(&base, &head);
    let text = if opts.json {
        render_json(&report)
    } else {
        render_text(&report)
    };
    let _ = out.write_all(text.as_bytes());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_both_modes() {
        assert_eq!(
            parse(&args(&["--base", "main", "--json"])).unwrap(),
            Some(Options {
                source: Source::Git {
                    repo: ".".into(),
                    base: "main".into(),
                    head: "HEAD".into()
                },
                json: true
            })
        );
        assert_eq!(
            parse(&args(&["--base-dir", "a", "--head-dir", "b"])).unwrap(),
            Some(Options {
                source: Source::Dirs {
                    base: "a".into(),
                    head: "b".into()
                },
                json: false
            })
        );
        assert_eq!(parse(&args(&["--help"])).unwrap(), None);
    }

    #[test]
    fn rejects_bad_arguments() {
        let e = |a: &[&str]| parse(&args(a)).unwrap_err();
        assert_eq!(e(&["--nope"]), "unknown argument `--nope`");
        assert_eq!(e(&["--base"]), "`--base` needs a value");
        assert_eq!(
            e(&["--base", "--upload-pack=x"]),
            "revision `--upload-pack=x` must not start with `-`"
        );
        assert!(e(&[]).starts_with("give either"));
        assert!(e(&["--base-dir", "a"]).starts_with("give either"));
        assert!(
            e(&["--base-dir", "a", "--head-dir", "b", "--head", "x"]).starts_with("give either")
        );
        assert!(e(&["--base", "a", "--base-dir", "b"]).starts_with("give either"));
    }

    #[test]
    fn json_escapes() {
        assert_eq!(json_str("a\"b\\c\nd\u{1}é"), "\"a\\\"b\\\\c\\nd\\u0001é\"");
    }
}
