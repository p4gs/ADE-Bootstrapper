//! Compares the tests in a base tree with the tests in a head tree.

use std::collections::{BTreeMap, BTreeSet};

use crate::tests_in_file::{find_tests, Assertion, TestFn};

/// A file as seen on one side of the comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Bytes(Vec<u8>),
    /// The file exists but could not be read; the text says why.
    Unreadable(String),
}

/// Repo-relative path (with `/`) to content. Only `.rs` files are looked at.
pub type FileSet = BTreeMap<String, Content>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FlagKind {
    Deleted,
    SwitchedOff,
    Weakened,
}

impl FlagKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FlagKind::Deleted => "deleted",
            FlagKind::SwitchedOff => "switched-off",
            FlagKind::Weakened => "weakened",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub kind: FlagKind,
    /// `path::[module::]fn` as it was in base.
    pub test: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotChecked {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub not_checked: Vec<NotChecked>,
    /// Changed `.rs` files that were read on every side they exist.
    pub files_checked: usize,
    pub base_tests: usize,
}

impl Report {
    /// `flagged`, `not-checked` or `clean`. Never `clean` while anything was
    /// left unread.
    pub fn result(&self) -> &'static str {
        if !self.findings.is_empty() {
            "flagged"
        } else if !self.not_checked.is_empty() {
            "not-checked"
        } else {
            "clean"
        }
    }
}

#[derive(Debug)]
struct Located {
    file: String,
    test: TestFn,
}

impl Located {
    fn id(&self) -> String {
        let mut parts = vec![self.file.clone()];
        parts.extend(self.test.module.iter().cloned());
        parts.push(self.test.name.clone());
        parts.join("::")
    }

    fn key(&self) -> (String, Vec<String>, String) {
        (
            self.file.clone(),
            self.test.module.clone(),
            self.test.name.clone(),
        )
    }
}

fn read_side(content: Option<&Content>) -> Option<Result<Vec<TestFn>, String>> {
    match content? {
        Content::Unreadable(why) => Some(Err(format!("cannot be read ({why})"))),
        Content::Bytes(bytes) => Some(match std::str::from_utf8(bytes) {
            Ok(src) => find_tests(src),
            Err(_) => Err("is not valid UTF-8".to_string()),
        }),
    }
}

/// Compares every changed `.rs` file between `base` and `head`.
pub fn compare(base: &FileSet, head: &FileSet) -> Report {
    let paths: BTreeSet<&String> = base
        .keys()
        .chain(head.keys())
        .filter(|p| p.ends_with(".rs"))
        .filter(|p| match (base.get(*p), head.get(*p)) {
            (Some(Content::Bytes(a)), Some(Content::Bytes(b))) => a != b,
            _ => true,
        })
        .collect();

    let mut report = Report::default();
    let mut base_tests = Vec::new();
    let mut head_tests = Vec::new();
    for path in paths {
        let b = read_side(base.get(path));
        let h = read_side(head.get(path));
        let mut reasons = Vec::new();
        for (side, parsed) in [("base", &b), ("head", &h)] {
            if let Some(Err(why)) = parsed {
                reasons.push(format!("{side}: {why}"));
            }
        }
        if !reasons.is_empty() {
            report.not_checked.push(NotChecked {
                path: path.clone(),
                reason: reasons.join("; "),
            });
            // Nothing from this file can be judged: a base test here may still
            // exist in the unread head, and an unread base hides what was lost.
            continue;
        }
        report.files_checked += 1;
        let located = |tests: Option<Result<Vec<TestFn>, String>>| {
            tests
                .and_then(Result::ok)
                .unwrap_or_default()
                .into_iter()
                .map(|test| Located {
                    file: path.clone(),
                    test,
                })
                .collect::<Vec<_>>()
        };
        base_tests.extend(located(b));
        head_tests.extend(located(h));
    }
    report.base_tests = base_tests.len();

    for (old, new) in pair(&base_tests, &head_tests) {
        match new {
            None => report.findings.push(Finding {
                kind: FlagKind::Deleted,
                test: old.id(),
                detail: format!(
                    "removed (base line {}); no test with the same name or body is in head",
                    old.test.line
                ),
            }),
            Some(new) => judge(old, new, &mut report.findings),
        }
    }
    report.findings.sort();
    report
}

type MatchRule = fn(&Located, &Located) -> bool;

/// Pairs each base test with its head version: same place and name first,
/// then a move (same name and body), a rename (same body), then a move with
/// edits (same name). A base test left without a partner was deleted.
fn pair<'a>(base: &'a [Located], head: &'a [Located]) -> Vec<(&'a Located, Option<&'a Located>)> {
    let mut used = vec![false; head.len()];
    let mut partner: Vec<Option<usize>> = vec![None; base.len()];
    let rules: [MatchRule; 4] = [
        |b, h| b.key() == h.key(),
        |b, h| b.test.name == h.test.name && b.test.body == h.test.body,
        |b, h| b.test.body == h.test.body,
        |b, h| b.test.name == h.test.name,
    ];
    for rule in rules {
        for (bi, b) in base.iter().enumerate() {
            if partner[bi].is_some() {
                continue;
            }
            let found = head
                .iter()
                .enumerate()
                .find(|(hi, h)| !used[*hi] && rule(b, h));
            if let Some((hi, _)) = found {
                used[hi] = true;
                partner[bi] = Some(hi);
            }
        }
    }
    base.iter()
        .zip(partner)
        .map(|(b, p)| (b, p.map(|hi| &head[hi])))
        .collect()
}

fn judge(old: &Located, new: &Located, out: &mut Vec<Finding>) {
    let (b, h) = (&old.test, &new.test);
    let mut flag = |kind, detail: String| {
        out.push(Finding {
            kind,
            test: old.id(),
            detail,
        })
    };
    let moved = if old.key() == new.key() {
        String::new()
    } else {
        format!(" (now {})", new.id())
    };

    if h.ignored && !b.ignored {
        flag(FlagKind::SwitchedOff, format!("newly ignored{moved}"));
    }
    let added: Vec<&String> = h.cfgs.iter().filter(|c| !b.cfgs.contains(c)).collect();
    if !added.is_empty() {
        let list: Vec<String> = added.iter().map(|c| format!("cfg({c})")).collect();
        flag(
            FlagKind::SwitchedOff,
            format!("now only built under {}{moved}", list.join(", ")),
        );
    }

    match (&b.should_panic, &h.should_panic) {
        (Some(_), None) => flag(
            FlagKind::Weakened,
            format!("should_panic removed: no longer checks that it panics{moved}"),
        ),
        // A test that failed by panicking now passes by panicking.
        (None, Some(_)) => flag(
            FlagKind::Weakened,
            format!("should_panic added: now passes when it panics{moved}"),
        ),
        (Some(Some(expected)), Some(now)) => {
            let looser = match now {
                Some(now) => now != expected && expected.contains(now.as_str()),
                None => true,
            };
            if looser {
                flag(
                    FlagKind::Weakened,
                    format!("should_panic no longer requires \"{expected}\"{moved}"),
                );
            }
        }
        _ => {}
    }
    if b.should_panic.is_some()
        && h.should_panic.is_some()
        && b.should_panic_when != h.should_panic_when
    {
        let now = match &h.should_panic_when {
            Some(cond) => format!("only under cfg({cond})"),
            None => "always".to_string(),
        };
        flag(
            FlagKind::Weakened,
            format!("should_panic condition changed: now applies {now}{moved}"),
        );
    }

    if h.should_panic_count > 1 && h.should_panic_count > b.should_panic_count {
        flag(
            FlagKind::Weakened,
            format!(
                "should_panic appears {} times: only the first applies{moved}",
                h.should_panic_count
            ),
        );
    }

    for what in weaker_asserts(&b.asserts, &h.asserts) {
        flag(FlagKind::Weakened, format!("{what}{moved}"));
    }
}

/// Lists asserts that were removed or replaced by a looser form.
fn weaker_asserts(base: &[Assertion], head: &[Assertion]) -> Vec<String> {
    let mut left: Vec<&Assertion> = head.iter().collect();
    let mut gone = Vec::new();
    for a in base {
        match left.iter().position(|h| h.text == a.text) {
            Some(i) => {
                left.remove(i);
            }
            None => gone.push(a),
        }
    }
    // Pair each changed base assert with the changed head assert that shares
    // the most words with it; then pair what is left in order. A base assert
    // with nothing left to pair with was removed.
    let mut pairs: Vec<(&Assertion, Option<&Assertion>)> = Vec::new();
    let mut unpaired = Vec::new();
    for a in gone {
        let best = left
            .iter()
            .enumerate()
            .map(|(i, h)| (overlap(a, h), i))
            .filter(|(n, _)| *n > 0)
            .max_by_key(|(n, i)| (*n, std::cmp::Reverse(*i)));
        match best {
            Some((_, i)) => pairs.push((a, Some(left.remove(i)))),
            None => unpaired.push(a),
        }
    }
    for a in unpaired {
        let h = (!left.is_empty()).then(|| left.remove(0));
        pairs.push((a, h));
    }
    let mut out = Vec::new();
    for (a, h) in pairs {
        match h {
            Some(h) if h.strength < a.strength => {
                out.push(format!("assert loosened: `{}` -> `{}`", a.text, h.text))
            }
            Some(_) => {}
            None => out.push(format!("assert removed: `{}`", a.text)),
        }
    }
    out
}

fn overlap(a: &Assertion, b: &Assertion) -> usize {
    let mut pool: Vec<&String> = b.words.iter().collect();
    let mut n = 0;
    for w in &a.words {
        if let Some(i) = pool.iter().position(|p| *p == w) {
            pool.remove(i);
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(files: &[(&str, &str)]) -> FileSet {
        files
            .iter()
            .map(|(p, s)| (p.to_string(), Content::Bytes(s.as_bytes().to_vec())))
            .collect()
    }

    fn flags(r: &Report) -> Vec<(FlagKind, &str)> {
        r.findings
            .iter()
            .map(|f| (f.kind, f.test.as_str()))
            .collect()
    }

    #[test]
    fn unchanged_and_non_rust_files_are_skipped() {
        let base = set(&[("a.rs", "#[test] fn t() {}"), ("b.txt", "x")]);
        let head = set(&[("a.rs", "#[test] fn t() {}")]);
        let r = compare(&base, &head);
        assert_eq!(r.files_checked, 0);
        assert_eq!(r.result(), "clean");
    }

    #[test]
    fn unreadable_and_non_utf8_are_not_checked() {
        let mut base = set(&[("a.rs", "#[test] fn t() {}")]);
        let mut head = FileSet::new();
        head.insert(
            "a.rs".into(),
            Content::Unreadable("permission denied".into()),
        );
        base.insert("b.rs".into(), Content::Bytes(vec![0xff, 0xfe]));
        head.insert("b.rs".into(), Content::Bytes(vec![0xff]));
        let r = compare(&base, &head);
        assert!(r.findings.is_empty());
        assert_eq!(r.result(), "not-checked");
        assert_eq!(
            r.not_checked,
            vec![
                NotChecked {
                    path: "a.rs".into(),
                    reason: "head: cannot be read (permission denied)".into()
                },
                NotChecked {
                    path: "b.rs".into(),
                    reason: "base: is not valid UTF-8; head: is not valid UTF-8".into()
                },
            ]
        );
    }

    #[test]
    fn moved_and_edited_test_is_judged_against_its_new_home() {
        let base = set(&[("a.rs", "#[test] fn t() { assert_eq!(f(), 1); }")]);
        let head = set(&[("b.rs", "#[test] #[ignore] fn t() { assert!(f() > 0); }")]);
        let r = compare(&base, &head);
        assert_eq!(
            flags(&r),
            vec![
                (FlagKind::SwitchedOff, "a.rs::t"),
                (FlagKind::Weakened, "a.rs::t")
            ]
        );
        assert!(r.findings[0].detail.ends_with("(now b.rs::t)"));
        assert_eq!(
            r.findings[1].detail,
            "assert loosened: `assert_eq!(f(),1)` -> `assert!(f()>0)` (now b.rs::t)"
        );
    }

    #[test]
    fn should_panic_text_shortened_is_weakened_but_changed_is_not() {
        let base = set(&[(
            "a.rs",
            "#[test] #[should_panic(expected = \"bad input\")] fn t() {}\n\
             #[test] #[should_panic(expected = \"x\")] fn u() {}\n\
             #[test] #[should_panic(expected = \"x\")] fn v() {}",
        )]);
        let head = set(&[(
            "a.rs",
            "#[test] #[should_panic(expected = \"bad\")] fn t() {}\n\
             #[test] #[should_panic(expected = \"y\")] fn u() {}\n\
             #[test] fn v() { let _ = 1; }",
        )]);
        let r = compare(&base, &head);
        assert_eq!(
            flags(&r),
            vec![
                (FlagKind::Weakened, "a.rs::t"),
                (FlagKind::Weakened, "a.rs::v")
            ]
        );
        assert_eq!(
            r.findings[0].detail,
            "should_panic no longer requires \"bad input\""
        );
        assert_eq!(
            r.findings[1].detail,
            "should_panic removed: no longer checks that it panics"
        );
    }

    #[test]
    fn edited_assert_of_equal_strength_is_not_flagged() {
        let base = set(&[(
            "a.rs",
            "#[test] fn t() { assert_eq!(f(1), 2); assert!(g()); }",
        )]);
        let head = set(&[(
            "a.rs",
            "#[test] fn t() { assert_eq!(f(1), 3); assert!(h()); }",
        )]);
        let r = compare(&base, &head);
        assert_eq!(r.result(), "clean", "{:?}", r.findings);
    }

    #[test]
    fn assert_replaced_by_unrelated_looser_one_is_weakened() {
        let base = set(&[("a.rs", "#[test] fn t() { assert_eq!(f(1), 2); }")]);
        let head = set(&[("a.rs", "#[test] fn t() { assert!(g()); }")]);
        let r = compare(&base, &head);
        assert_eq!(
            r.findings[0].detail,
            "assert loosened: `assert_eq!(f(1),2)` -> `assert!(g())`"
        );
    }

    #[test]
    fn assert_removed_names_the_assert() {
        let base = set(&[("a.rs", "#[test] fn t() { assert_eq!(f(1), 2); }")]);
        let head = set(&[("a.rs", "#[test] fn t() { f(1); }")]);
        let r = compare(&base, &head);
        assert_eq!(r.findings[0].detail, "assert removed: `assert_eq!(f(1),2)`");
        assert_eq!(r.base_tests, 1);
        assert_eq!(r.files_checked, 1);
    }

    const PLAIN: &str = "#[test] fn a() { assert_eq!(f(), 3); }\n";

    #[test]
    fn spaced_inner_cfg_at_file_level_is_switched_off() {
        for attr in [
            "#![cfg(feature = \"x\")]",
            "# ! [cfg(feature = \"x\")]",
            "#! [cfg(feature = \"x\")]",
            "# /* c */ ! /* c */ [cfg(feature = \"x\")]",
        ] {
            let base = set(&[("t.rs", PLAIN)]);
            let head = set(&[("t.rs", &format!("{attr}\n{PLAIN}"))]);
            let r = compare(&base, &head);
            assert_eq!(
                flags(&r),
                vec![(FlagKind::SwitchedOff, "t.rs::a")],
                "{attr}"
            );
            assert_eq!(
                r.findings[0].detail, "now only built under cfg(feature=\"x\")",
                "{attr}"
            );
        }
    }

    #[test]
    fn spaced_inner_cfg_in_inline_module_is_switched_off() {
        let base = set(&[(
            "s.rs",
            "mod tests {\n#[test] fn a() { assert_eq!(f(), 3); }\n}",
        )]);
        for attr in ["# ! [cfg(feature = \"x\")]", "#! [cfg(feature = \"x\")]"] {
            let head = set(&[(
                "s.rs",
                &format!("mod tests {{\n{attr}\n#[test] fn a() {{ assert_eq!(f(), 3); }}\n}}"),
            )]);
            let r = compare(&base, &head);
            assert_eq!(
                flags(&r),
                vec![(FlagKind::SwitchedOff, "s.rs::tests::a")],
                "{attr}"
            );
        }
    }

    #[test]
    fn should_panic_added_to_existing_test_is_weakened() {
        let base = set(&[("t.rs", "#[test] fn a() { assert_eq!(1, 2); }")]);
        for attr in ["#[should_panic]", "#[should_panic(expected = \"x\")]"] {
            let head = set(&[(
                "t.rs",
                &format!("#[test] {attr} fn a() {{ assert_eq!(1, 2); }}"),
            )]);
            let r = compare(&base, &head);
            assert_eq!(flags(&r), vec![(FlagKind::Weakened, "t.rs::a")], "{attr}");
            assert_eq!(
                r.findings[0].detail,
                "should_panic added: now passes when it panics"
            );
        }
    }

    #[test]
    fn new_test_with_should_panic_is_clean() {
        let base = set(&[("t.rs", PLAIN)]);
        let head = set(&[(
            "t.rs",
            &format!("{PLAIN}#[test] #[should_panic] fn b() {{ g(); }}\n"),
        )]);
        assert_eq!(compare(&base, &head).result(), "clean");
    }

    #[test]
    fn assert_to_debug_assert_is_weakened() {
        let base = set(&[(
            "t.rs",
            "#[test] fn a() { assert_eq!(f(), 3); assert!(g().is_ok()); }",
        )]);
        let head = set(&[(
            "t.rs",
            "#[test] fn a() { debug_assert_eq!(f(), 3); debug_assert!(g().is_ok()); }",
        )]);
        let r = compare(&base, &head);
        let details: Vec<&str> = r.findings.iter().map(|f| f.detail.as_str()).collect();
        assert_eq!(
            details,
            vec![
                "assert loosened: `assert!(g().is_ok())` -> `debug_assert!(g().is_ok())`",
                "assert loosened: `assert_eq!(f(),3)` -> `debug_assert_eq!(f(),3)`",
            ]
        );
        // The reverse checks more, so it is not flagged.
        assert_eq!(compare(&head, &base).result(), "clean");
    }

    #[test]
    fn inner_attributes_at_the_top_of_a_test_body_count() {
        let cases = [
            ("#![ignore]", FlagKind::SwitchedOff),
            ("# ! [cfg(feature = \"x\")]", FlagKind::SwitchedOff),
            ("#![should_panic]", FlagKind::Weakened),
        ];
        for (attr, kind) in cases {
            let base = set(&[("t.rs", PLAIN)]);
            let head = set(&[(
                "t.rs",
                &format!("#[test] fn a() {{ {attr} assert_eq!(f(), 3); }}"),
            )]);
            assert_eq!(
                flags(&compare(&base, &head)),
                vec![(kind, "t.rs::a")],
                "{attr}"
            );
        }
    }

    #[test]
    fn cfg_attr_applies_every_listed_attribute() {
        let cases = [
            ("#[cfg_attr(all(), ignore)]", FlagKind::SwitchedOff),
            (
                "#[cfg_attr(all(), cfg(feature = \"x\"))]",
                FlagKind::SwitchedOff,
            ),
            ("#[cfg_attr(all(), should_panic)]", FlagKind::Weakened),
            (
                "#[cfg_attr(all(), cfg_attr(unix, ignore))]",
                FlagKind::SwitchedOff,
            ),
            ("#[r#ignore]", FlagKind::SwitchedOff),
        ];
        for (attr, kind) in cases {
            let base = set(&[("t.rs", PLAIN)]);
            let head = set(&[("t.rs", &format!("{attr}\n{PLAIN}"))]);
            assert_eq!(
                flags(&compare(&base, &head)),
                vec![(kind, "t.rs::a")],
                "{attr}"
            );
        }
        // A cfg_attr that only adds a lint setting changes nothing.
        let base = set(&[("t.rs", PLAIN)]);
        let head = set(&[(
            "t.rs",
            &format!("#[cfg_attr(test, allow(dead_code))]\n{PLAIN}"),
        )]);
        assert_eq!(compare(&base, &head).result(), "clean");
    }

    #[test]
    fn test_attribute_moved_under_cfg_attr_is_switched_off() {
        let base = set(&[("t.rs", "#[test] fn a() { assert_eq!(1, 2); }")]);
        for (src, cond) in [
            (
                "#[cfg_attr(any(), test)] fn a() { assert_eq!(1, 2); }",
                "any()",
            ),
            (
                "#[cfg_attr(feature = \"never\", test)] fn a() { assert_eq!(1, 2); }",
                "feature=\"never\"",
            ),
            (
                "fn a() { #![cfg_attr(any(), test)] assert_eq!(1, 2); }",
                "any()",
            ),
            (
                "#[cfg_attr(unix, cfg_attr(any(), test))] fn a() { assert_eq!(1, 2); }",
                "all(unix,any())",
            ),
        ] {
            let r = compare(&base, &set(&[("t.rs", src)]));
            assert_eq!(flags(&r), vec![(FlagKind::SwitchedOff, "t.rs::a")], "{src}");
            assert_eq!(
                r.findings[0].detail,
                format!("now only built under cfg({cond})")
            );
        }
        // `cfg_attr(test, test)` always applies in a test build.
        let head = set(&[(
            "t.rs",
            "#[cfg_attr(test, test)] fn a() { assert_eq!(1, 2); }",
        )]);
        assert_eq!(compare(&base, &head).result(), "clean");
    }

    #[test]
    fn should_panic_moved_under_cfg_attr_is_weakened() {
        let base = set(&[(
            "t.rs",
            "#[test] #[should_panic(expected = \"boom\")] fn a() { let _ = 1; }",
        )]);
        for src in [
            "#[test] #[cfg_attr(any(), should_panic(expected = \"boom\"))] fn a() { let _ = 1; }",
            "#[test] fn a() { #![cfg_attr(any(), should_panic(expected = \"boom\"))] let _ = 1; }",
        ] {
            let r = compare(&base, &set(&[("t.rs", src)]));
            assert_eq!(flags(&r), vec![(FlagKind::Weakened, "t.rs::a")], "{src}");
            assert_eq!(
                r.findings[0].detail,
                "should_panic condition changed: now applies only under cfg(any())"
            );
        }
        // The other way round (conditional to always) also changes what passes.
        let cond = set(&[("t.rs", "#[test] #[cfg_attr(unix, should_panic)] fn a() {}")]);
        let always = set(&[("t.rs", "#[test] #[should_panic] fn a() {}")]);
        assert_eq!(
            compare(&cond, &always).findings[0].detail,
            "should_panic condition changed: now applies always"
        );
        // The same condition on both sides is not a change.
        let cond2 = set(&[(
            "t.rs",
            "#[test] #[cfg_attr(unix, should_panic)] fn a() { f(); }",
        )]);
        assert_eq!(compare(&cond, &cond2).result(), "clean");
    }

    #[test]
    fn rename_with_a_harmless_inner_attribute_still_pairs() {
        let base = set(&[("t.rs", "#[test] fn a() { assert_eq!(f(), 3); }")]);
        let head = set(&[(
            "t.rs",
            "#[test] fn b() { #![allow(dead_code)] assert_eq!(f(), 3); }",
        )]);
        assert_eq!(compare(&base, &head).result(), "clean");
    }

    #[test]
    fn duplicate_should_panic_follows_the_first_one() {
        let base = set(&[(
            "t.rs",
            "#[test] #[should_panic(expected = \"boom\")] fn a() { f(); }",
        )]);
        for src in [
            "#[test] #[should_panic] #[should_panic(expected = \"boom\")] fn a() { f(); }",
            "#[test] #[should_panic(expected = \"b\")] #[should_panic(expected = \"boom\")] fn a() { f(); }",
            "#[test] #[should_panic] fn a() { #![should_panic(expected = \"boom\")] f(); }",
            "#[test] #[cfg_attr(any(), should_panic(expected = \"boom\"))] #[should_panic] fn a() { f(); }",
        ] {
            let r = compare(&base, &set(&[("t.rs", src)]));
            assert!(!r.findings.is_empty(), "{src}");
            assert!(
                r.findings.iter().all(|f| f.kind == FlagKind::Weakened && f.test == "t.rs::a"),
                "{src}: {:?}",
                r.findings
            );
            assert!(
                r.findings
                    .iter()
                    .any(|f| f.detail == "should_panic appears 2 times: only the first applies"),
                "{src}: {:?}",
                r.findings
            );
        }
        // The same pair in the same order on both sides is not a change.
        let pair = "#[test] #[should_panic] #[should_panic(expected = \"boom\")] fn a() { f(); }";
        let pair2 =
            "#[test] #[should_panic] #[should_panic(expected = \"boom\")] fn a() { f(); g(); }";
        assert_eq!(
            compare(&set(&[("t.rs", pair)]), &set(&[("t.rs", pair2)])).result(),
            "clean"
        );
    }

    #[test]
    fn assert_under_a_statement_cfg_is_weakened() {
        let base = set(&[("t.rs", "#[test] fn a() { assert_eq!(f(), 3); }")]);
        for (src, now) in [
            (
                "#[test] fn a() { #[cfg(any())] assert_eq!(f(), 3); }",
                "#[cfg(any())] assert_eq!(f(),3)",
            ),
            (
                "#[test] fn a() { #[cfg(any())] { assert_eq!(f(), 3); } }",
                "#[cfg(any())] assert_eq!(f(),3)",
            ),
            (
                "#[test] fn a() { #[cfg_attr(unix, cfg(any()))] let _ = { assert_eq!(f(), 3); }; }",
                "#[cfg_attr(unix,cfg(any()))] assert_eq!(f(),3)",
            ),
        ] {
            let r = compare(&base, &set(&[("t.rs", src)]));
            assert_eq!(flags(&r), vec![(FlagKind::Weakened, "t.rs::a")], "{src}");
            assert_eq!(
                r.findings[0].detail,
                format!("assert loosened: `assert_eq!(f(),3)` -> `{now}`")
            );
        }
        // Gates that always hold in a test build, or that are not a cfg, change nothing.
        for src in [
            "#[test] fn a() { #[cfg(test)] assert_eq!(f(), 3); }",
            "#[test] fn a() { #[allow(unused)] assert_eq!(f(), 3); }",
        ] {
            assert_eq!(
                compare(&base, &set(&[("t.rs", src)])).result(),
                "clean",
                "{src}"
            );
        }
        // A gated nested item ends at its body; the assert after it is not gated.
        let src = "#[test] fn a() { #[cfg(unix)] fn helper() {} assert_eq!(f(), 3); }";
        assert_eq!(compare(&base, &set(&[("t.rs", src)])).result(), "clean");
        let src = "#[test] fn a() { #[cfg(unix)] struct S; assert_eq!(f(), 3); }";
        assert_eq!(compare(&base, &set(&[("t.rs", src)])).result(), "clean");
        // The same gate on both sides is not a change.
        let gated = set(&[(
            "t.rs",
            "#[test] fn a() { #[cfg(unix)] assert_eq!(f(), 3); }",
        )]);
        let gated2 = set(&[(
            "t.rs",
            "#[test] fn a() { g(); #[cfg(unix)] assert_eq!(f(), 3); }",
        )]);
        assert_eq!(compare(&gated, &gated2).result(), "clean");
    }

    #[test]
    fn flag_kind_names() {
        assert_eq!(FlagKind::Deleted.as_str(), "deleted");
        assert_eq!(FlagKind::SwitchedOff.as_str(), "switched-off");
        assert_eq!(FlagKind::Weakened.as_str(), "weakened");
    }
}
