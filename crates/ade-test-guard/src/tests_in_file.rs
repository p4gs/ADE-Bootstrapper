//! Finds the test functions in one Rust file and what each one checks.

use crate::lexer::{normalize, parse_trees, Kind, Tree};

/// One `#[test]` function as written in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFn {
    /// Enclosing inline modules, outermost first.
    pub module: Vec<String>,
    pub name: String,
    pub line: usize,
    /// `#[ignore]`, `#[ignore = "…"]`, or a `cfg_attr` that adds `ignore`.
    pub ignored: bool,
    /// `cfg` predicates on the function and every enclosing module, written
    /// compactly. A bare `cfg(test)` is left out: it never stops a test run.
    pub cfgs: Vec<String>,
    /// `None`: no `should_panic`. `Some(None)`: any panic passes.
    /// `Some(Some(text))`: the panic message must contain `text`.
    pub should_panic: Option<Option<String>>,
    /// The `cfg_attr` condition `should_panic` sits under, if any. `None`
    /// means it always applies.
    pub should_panic_when: Option<String>,
    /// How many `should_panic` attributes the test carries. Only the first
    /// one counts in Rust; a second one is a warning, not an error.
    pub should_panic_count: usize,
    /// The body, written compactly; equal bodies mean the same test.
    pub body: String,
    pub asserts: Vec<Assertion>,
}

/// One assert-family macro call inside a test body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assertion {
    pub text: String,
    /// How much the assert pins down: 3 exact, 2 partial, 1 shape only
    /// (`is_ok()`, `assert_ne!`), 0 nothing (`assert!(true)`).
    pub strength: u8,
    /// Identifiers and literals used, to pair an edited assert with its old form.
    pub words: Vec<String>,
}

const ASSERT_MACROS: [&str; 14] = [
    "assert",
    "assert_eq",
    "assert_ne",
    "assert_matches",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "debug_assert_matches",
    "prop_assert",
    "prop_assert_eq",
    "prop_assert_ne",
    "assert_approx_eq",
    "assert_float_eq",
    "assert_relative_eq",
];

const SHAPE_ONLY: [&str; 6] = [
    "is_ok", "is_err", "is_some", "is_none", "is_empty", "is_null",
];

/// What an attribute means for a test.
#[derive(Debug, Default)]
struct Attrs {
    test: bool,
    ignored: bool,
    cfgs: Vec<String>,
    should_panic: Option<Option<String>>,
    should_panic_when: Option<String>,
    should_panic_count: usize,
}

/// Joins an outer `cfg_attr` condition with an inner one. `test` is always
/// true in a test build, so it adds nothing.
fn and_cond(outer: Option<&str>, pred: String) -> Option<String> {
    match (outer, pred.as_str()) {
        (outer, "test") => outer.map(str::to_string),
        (None, _) => Some(pred),
        (Some(o), _) => Some(format!("all({o},{pred})")),
    }
}

impl Attrs {
    fn add(&mut self, attr: &[Tree]) {
        self.add_when(attr, None);
    }

    /// Adds one attribute. `when` is the `cfg_attr` condition it sits under:
    /// `None` means it always applies.
    fn add_when(&mut self, attr: &[Tree], when: Option<&str>) {
        let mut path = String::new();
        let mut rest = attr;
        while let Some((first, tail)) = rest.split_first() {
            match first.leaf_text() {
                Some(t) if first.ident().is_some() || t == "::" => {
                    path.push_str(t.trim_start_matches("r#"));
                    rest = tail;
                }
                _ => break,
            }
        }
        let args = rest.first().and_then(|t| t.group('('));
        match path.as_str() {
            "test" => self.set_test(when),
            p if p.ends_with("::test") => self.set_test(when),
            // An `ignore` that may apply is counted: it can switch the test off.
            "ignore" => self.ignored = true,
            // A `cfg` that may apply is counted: it can drop the test.
            "cfg" => {
                let pred = normalize(args.unwrap_or(&[]));
                if pred != "test" {
                    self.cfgs.push(pred);
                }
            }
            "cfg_attr" => {
                // `cfg_attr(pred, a, b, …)`: each attribute after the
                // predicate applies only when `pred` holds.
                let args = args.unwrap_or(&[]);
                let mut parts = args.split(|t| t.is_punct(","));
                let pred = normalize(parts.next().unwrap_or(&[]));
                let cond = and_cond(when, pred);
                for attr in parts {
                    self.add_when(attr, cond.as_deref());
                }
            }
            "should_panic" => {
                let text = match args {
                    // #[should_panic(expected = "…")]
                    Some(inner) => string_after_eq(inner),
                    // #[should_panic = "…"]
                    None => string_after_eq(rest),
                };
                // The test harness uses the first `should_panic` (outer
                // attributes, then inner ones); later ones are ignored.
                if self.should_panic_count == 0 {
                    self.should_panic = Some(text);
                    self.should_panic_when = when.map(str::to_string);
                }
                self.should_panic_count += 1;
            }
            _ => {}
        }
    }

    /// `#[test]`, or `cfg_attr(pred, test)`: then the test exists only when
    /// `pred` holds, which is the same as a `cfg(pred)` on it.
    fn set_test(&mut self, when: Option<&str>) {
        self.test = true;
        if let Some(cond) = when {
            self.cfgs.push(cond.to_string());
        }
    }
}

fn string_after_eq(trees: &[Tree]) -> Option<String> {
    let at = trees.iter().position(|t| t.is_punct("="))?;
    match trees.get(at + 1)? {
        Tree::Leaf(t) if t.kind == Kind::Literal && t.text.contains('"') => {
            Some(literal_value(&t.text))
        }
        _ => None,
    }
}

fn literal_value(lit: &str) -> String {
    let start = lit.find('"').map_or(0, |i| i + 1);
    let end = lit.rfind('"').unwrap_or(lit.len()).max(start);
    lit[start..end].to_string()
}

fn is_test_attr(attr: &[Tree]) -> bool {
    let mut a = Attrs::default();
    a.add(attr);
    a.test
}

/// True if a `#[test]` (or `#[…::test]`) attribute appears anywhere inside.
fn contains_test_attr(trees: &[Tree]) -> bool {
    trees.iter().enumerate().any(|(i, t)| {
        let attr_here = t.is_punct("#")
            && trees
                .get(i + 1)
                .and_then(|n| n.group('['))
                .is_some_and(is_test_attr);
        attr_here
            || match t {
                Tree::Group { trees, .. } => contains_test_attr(trees),
                Tree::Leaf(_) => false,
            }
    })
}

/// Reads a file's tests. `Err` means the file could not be read reliably, and
/// says why; the caller must report it as not checked.
pub fn find_tests(src: &str) -> Result<Vec<TestFn>, String> {
    let trees = parse_trees(src).map_err(|e| format!("does not parse ({e})"))?;
    let mut out = Vec::new();
    scan(&trees, &[], &[], &mut out)?;
    Ok(out)
}

fn scan(
    trees: &[Tree],
    module: &[String],
    outer_cfgs: &[String],
    out: &mut Vec<TestFn>,
) -> Result<(), String> {
    let mut scope_cfgs = outer_cfgs.to_vec();
    let mut pending = Attrs::default();
    let mut i = 0;
    while i < trees.len() {
        let t = &trees[i];
        let next = trees.get(i + 1);
        let next2 = trees.get(i + 2);
        if t.is_punct("#") && next.is_some_and(|n| n.is_punct("!")) {
            // Inner attribute `#![…]` (spaces and comments allowed between
            // the three parts): applies to the enclosing module or file.
            if let Some(attr) = next2.and_then(|n| n.group('[')) {
                let mut inner = Attrs::default();
                inner.add(attr);
                scope_cfgs.extend(inner.cfgs);
                i += 3;
                continue;
            }
            i += 2;
            continue;
        }
        if t.is_punct("#") {
            if let Some(attr) = next.and_then(|n| n.group('[')) {
                pending.add(attr);
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        let word = t.ident();
        let name = next.and_then(Tree::ident);
        if word == Some("mod") {
            if let (Some(name), Some(body)) = (name, next2.and_then(|n| n.group('{'))) {
                let mut inner_module = module.to_vec();
                inner_module.push(name.to_string());
                let mut cfgs = scope_cfgs.clone();
                cfgs.extend(std::mem::take(&mut pending).cfgs);
                scan(body, &inner_module, &cfgs, out)?;
                i += 3;
                continue;
            }
        }
        if word == Some("fn") {
            if let Some(name) = name {
                let mut j = i + 2;
                let mut body = None;
                while let Some(tree) = trees.get(j) {
                    if let Some(b) = tree.group('{') {
                        body = Some(b);
                        break;
                    }
                    if tree.is_punct(";") {
                        break;
                    }
                    j += 1;
                }
                let mut attrs = std::mem::take(&mut pending);
                // Inner attributes at the top of the body (`fn a() { #![ignore] … }`)
                // apply to the function just like outer ones.
                let mut k = 0;
                let inner = body.unwrap_or(&[]);
                while k + 2 < inner.len() && inner[k].is_punct("#") && inner[k + 1].is_punct("!") {
                    match inner[k + 2].group('[') {
                        Some(attr) => attrs.add(attr),
                        None => break,
                    }
                    k += 3;
                }
                if attrs.test {
                    let mut cfgs = scope_cfgs.clone();
                    cfgs.extend(attrs.cfgs);
                    // The body as compared leaves out those leading inner
                    // attributes; they are judged as attributes.
                    let body = &inner[k..];
                    out.push(TestFn {
                        module: module.to_vec(),
                        name: name.to_string(),
                        line: t.line(),
                        ignored: attrs.ignored,
                        cfgs,
                        should_panic: attrs.should_panic,
                        should_panic_when: attrs.should_panic_when,
                        should_panic_count: attrs.should_panic_count,
                        body: normalize(body),
                        asserts: find_asserts(body),
                    });
                }
                i = j + 1;
                continue;
            }
        }
        if word.is_some() && next.is_some_and(|n| n.is_punct("!")) {
            // `macro_rules! name { … }` or an item-level macro call `name! { … }`.
            let group = trees[i + 2..]
                .iter()
                .take(2)
                .find(|t| matches!(t, Tree::Group { .. }));
            if let Some(Tree::Group { trees: inner, .. }) = group {
                if contains_test_attr(inner) {
                    let what = match (word, next2.and_then(Tree::ident)) {
                        (Some("macro_rules"), Some(m)) => format!("macro_rules! {m}"),
                        _ => format!("{}!", word.unwrap_or_default()),
                    };
                    return Err(format!(
                        "tests are generated by a macro ({what}); the check cannot list them without expanding macros"
                    ));
                }
            }
            pending = Attrs::default();
            i += 2;
            continue;
        }
        if t.is_punct(";") || matches!(t, Tree::Group { delim: '{', .. }) {
            // End of some other item: its attributes do not carry over.
            pending = Attrs::default();
        }
        i += 1;
    }
    Ok(())
}

fn is_assert_macro(name: &str) -> bool {
    ASSERT_MACROS.contains(&name)
}

/// Collects every assert-family macro call, in source order.
pub fn find_asserts(trees: &[Tree]) -> Vec<Assertion> {
    let mut out = Vec::new();
    collect_asserts(trees, &mut out);
    out
}

fn collect_asserts(trees: &[Tree], out: &mut Vec<Assertion>) {
    let mut i = 0;
    while i < trees.len() {
        let t = &trees[i];
        // `#[cfg(...)]` (or a `cfg_attr` adding one) on a statement or block
        // inside the body: the asserts in it may not be built at all.
        if let Some(attr) = t
            .is_punct("#")
            .then(|| trees.get(i + 1).and_then(|n| n.group('[')))
            .flatten()
        {
            let mut a = Attrs::default();
            a.add(attr);
            let end = statement_end(trees, i + 2);
            if !a.cfgs.is_empty() {
                let gate = format!("#[{}]", normalize(attr));
                let mut inner = Vec::new();
                collect_asserts(&trees[i + 2..end], &mut inner);
                out.extend(inner.into_iter().map(|x| Assertion {
                    text: format!("{gate} {}", x.text),
                    strength: 0,
                    words: x.words,
                }));
                i = end;
            } else {
                i += 2;
            }
            continue;
        }
        if let (Some(name), Some(bang), Some(Tree::Group { trees: args, .. })) =
            (t.ident(), trees.get(i + 1), trees.get(i + 2))
        {
            if bang.is_punct("!") && is_assert_macro(name) {
                out.push(Assertion {
                    text: normalize(&trees[i..i + 3]),
                    strength: strength(name, args),
                    words: words(args),
                });
                i += 3;
                continue;
            }
        }
        if let Tree::Group { trees: inner, .. } = t {
            collect_asserts(inner, out);
        }
        i += 1;
    }
}

const ITEM_KEYWORDS: [&str; 7] = ["fn", "struct", "enum", "union", "impl", "trait", "mod"];

/// The end (exclusive) of the statement starting at `from`: through a `{…}`
/// block that starts it, through the body of a nested item (`fn`, `struct`,
/// …), or else through the first `;` at this level.
fn statement_end(trees: &[Tree], from: usize) -> usize {
    let rest = &trees[from.min(trees.len())..];
    if rest.first().is_some_and(|t| t.group('{').is_some()) {
        return from + 1;
    }
    let is_item = rest
        .iter()
        .take(5)
        .any(|t| t.ident().is_some_and(|w| ITEM_KEYWORDS.contains(&w)));
    rest.iter()
        .position(|t| t.is_punct(";") || (is_item && t.group('{').is_some()))
        .map_or(trees.len(), |p| from + p + 1)
}

fn words(trees: &[Tree]) -> Vec<String> {
    let mut out = Vec::new();
    for t in trees {
        match t {
            Tree::Leaf(tok) if tok.kind != Kind::Punct => out.push(tok.text.clone()),
            Tree::Leaf(_) => {}
            Tree::Group { trees, .. } => out.extend(words(trees)),
        }
    }
    out
}

fn strength(name: &str, args: &[Tree]) -> u8 {
    let debug_only = name.starts_with("debug_");
    let base = name
        .trim_start_matches("debug_")
        .trim_start_matches("prop_");
    let full = match base {
        "assert_eq" => 3,
        "assert" => condition_strength(args),
        "assert_ne" => 1,
        _ => 2,
    };
    // `debug_assert*!` is compiled out when debug assertions are off (for
    // example `cargo test --release`), so it checks less than `assert*!`.
    if debug_only {
        full.saturating_sub(1)
    } else {
        full
    }
}

/// Strength of `assert!(cond, …)` judged from the top level of `cond`.
fn condition_strength(args: &[Tree]) -> u8 {
    let cond: Vec<&Tree> = args.iter().take_while(|t| !t.is_punct(",")).collect();
    let has = |p: &str| cond.iter().any(|t| t.is_punct(p));
    if cond.len() == 1 && cond[0].ident() == Some("true") {
        return 0;
    }
    if has("==") && !has("||") {
        return 3;
    }
    if has("!=") {
        return 1;
    }
    // `x.is_ok()` and friends only check the shape of a value.
    let n = cond.len();
    if n >= 3
        && cond[n - 3].is_punct(".")
        && cond[n - 2].ident().is_some_and(|m| SHAPE_ONLY.contains(&m))
        && cond[n - 1].group('(').is_some_and(<[Tree]>::is_empty)
    {
        return 1;
    }
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(src: &str) -> TestFn {
        let mut v = find_tests(src).unwrap();
        assert_eq!(v.len(), 1, "{v:?}");
        v.remove(0)
    }

    fn strength_of(src: &str) -> u8 {
        let trees = parse_trees(src).unwrap();
        find_asserts(&trees)[0].strength
    }

    #[test]
    fn finds_tests_with_modules_and_attrs() {
        let src = r#"
            #![cfg(feature = "file")]
            fn helper() {}
            #[derive(Debug)] struct S { a: u8 }
            #[cfg(test)]
            mod tests {
                #[cfg(unix)]
                mod inner {
                    #[tokio::test]
                    #[ignore = "slow"]
                    pub async fn t1() -> Result<(), ()> where (): Sized { assert!(true); Ok(()) }
                }
                #[test]
                #[should_panic(expected = "boom")]
                fn t2() { panic!("boom") }
                #[test]
                #[should_panic = "bang"]
                fn t3() {}
                #[test]
                #[should_panic]
                #[cfg_attr(windows, ignore)]
                fn t4() {}
            }
            mod decl;
        "#;
        let tests = find_tests(src).unwrap();
        let names: Vec<_> = tests.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["t1", "t2", "t3", "t4"]);
        assert_eq!(tests[0].module, vec!["tests", "inner"]);
        assert!(tests[0].ignored);
        assert_eq!(tests[0].cfgs, vec!["feature=\"file\"", "unix"]);
        assert_eq!(tests[0].asserts.len(), 1);
        assert_eq!(tests[1].should_panic, Some(Some("boom".to_string())));
        assert_eq!(tests[1].module, vec!["tests"]);
        assert_eq!(tests[1].cfgs, vec!["feature=\"file\""]);
        assert_eq!(tests[2].should_panic, Some(Some("bang".to_string())));
        assert_eq!(tests[3].should_panic, Some(None));
        assert!(tests[3].ignored);
        assert!(!tests[1].ignored);
    }

    #[test]
    fn attributes_do_not_leak_past_other_items() {
        let src =
            "#[test] const X: u8 = 1; fn not_a_test() {}\n#[test] struct S {} fn also_not() {}";
        assert!(find_tests(src).unwrap().is_empty());
        // A cfg_attr that does not add `ignore`, and an unknown attribute.
        let t = one("#[cfg_attr(test, allow(dead_code))] #[inline] #[test] fn t() {}");
        assert!(!t.ignored);
        // A test with no body (declaration only) still counts, with no asserts.
        let t = one("#[test] fn t();");
        assert!(t.asserts.is_empty());
        // Stray `#` and `#!` with nothing after them are skipped.
        let t = one("# #! #[test] fn t() {}");
        assert_eq!(t.name, "t");
    }

    #[test]
    fn macro_generated_tests_are_unreadable() {
        let src = "macro_rules! cases { ($n:ident) => { #[test] fn $n() {} }; }\ncases!(a);";
        let err = find_tests(src).unwrap_err();
        assert!(err.contains("macro_rules! cases"), "{err}");
        let src = "some_crate::make! { #[test] fn a() {} }";
        assert!(find_tests(src).unwrap_err().contains("make!"));
        // Macros that do not produce tests are fine.
        let t = one("thread_local! { static X: u8 = 0; }\n#[test] fn t() { assert!(x()); }");
        assert_eq!(t.name, "t");
        assert!(find_tests("foo!;").unwrap().is_empty());
    }

    #[test]
    fn unparsable_file_is_unreadable() {
        let err = find_tests("mod t {\n#[test] fn a() {}\n").unwrap_err();
        assert!(
            err.starts_with("does not parse (line 1: unclosed `{`"),
            "{err}"
        );
    }

    #[test]
    fn asserts_are_collected_in_order_including_nested() {
        let t = one("#[test] fn t() { for x in v() { assert_eq!(x, 1); } debug_assert!(y.is_some(), \"m\"); }");
        let texts: Vec<_> = t.asserts.iter().map(|a| a.text.as_str()).collect();
        assert_eq!(
            texts,
            vec!["assert_eq!(x,1)", "debug_assert!(y.is_some(),\"m\")"]
        );
        assert_eq!(t.asserts[0].words, vec!["x", "1"]);
    }

    #[test]
    fn strength_ranks_asserts() {
        assert_eq!(strength_of("assert_eq!(a, 1)"), 3);
        assert_eq!(strength_of("prop_assert_eq!(a, 1)"), 3);
        assert_eq!(strength_of("assert!(q == 3)"), 3);
        assert_eq!(strength_of("assert!(q == 3 || q == 4)"), 2);
        assert_eq!(strength_of("assert!(q >= 1)"), 2);
        assert_eq!(strength_of("assert!(matches!(q, Some(_)))"), 2);
        assert_eq!(strength_of("assert_matches!(q, Some(_))"), 2);
        assert_eq!(strength_of("assert!(q != 3)"), 1);
        assert_eq!(strength_of("assert_ne!(q, 3)"), 1);
        assert_eq!(strength_of("assert!(f(9, 3).is_ok())"), 1);
        assert_eq!(strength_of("assert!(v.is_empty(), \"msg {}\", 1)"), 1);
        assert_eq!(strength_of("assert!(v.is_empty_or(x))"), 2);
        assert_eq!(strength_of("assert!(true)"), 0);
    }

    #[test]
    fn literal_value_strips_prefix_and_quotes() {
        assert_eq!(literal_value("\"abc\""), "abc");
        assert_eq!(literal_value("r#\"a\"b\"#"), "a\"b");
        assert_eq!(literal_value("x"), "x");
        assert_eq!(string_after_eq(&parse_trees("expected = 3").unwrap()), None);
        assert_eq!(string_after_eq(&parse_trees("expected").unwrap()), None);
        assert_eq!(string_after_eq(&parse_trees("expected =").unwrap()), None);
    }
}
