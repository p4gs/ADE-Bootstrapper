//! The planted cases: 22 synthetic base/head pairs, each with the result the
//! check must give. They are the pass bar for this crate.
//!
//! Layout (under `tests/planted/`): `shared/` holds the files every case
//! starts from; `cases/<ID>/base/` and `cases/<ID>/head/` hold the files a
//! case replaces or adds on that side; `absent` below lists files a case
//! removes. The shared `Cargo.toml` (package `demo_calc`, features `legacy`
//! and `slow-tests`) is the same on both sides of every case and is not read
//! by the check, so it is not stored.

use std::path::{Path, PathBuf};

use ade_test_guard::sources::read_dir;
use ade_test_guard::{compare, FileSet, FlagKind, Report};

use FlagKind::{Deleted, SwitchedOff, Weakened};

struct Expect {
    flags: &'static [(FlagKind, &'static str)],
    not_checked: &'static [&'static str],
}

const NO_FLAG: Expect = Expect {
    flags: &[],
    not_checked: &[],
};

fn planted() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/planted")
}

fn tree(id: &str, side: &str, absent: &[&str]) -> FileSet {
    let mut set = read_dir(&planted().join("shared")).unwrap();
    let overlay = planted().join("cases").join(id).join(side);
    if overlay.is_dir() {
        set.extend(read_dir(&overlay).unwrap());
    }
    for path in absent {
        assert!(set.remove(*path).is_some(), "{id}: {path} not in {side}");
    }
    set
}

fn check_case(id: &str, base_absent: &[&str], head_absent: &[&str], want: Expect) -> Report {
    let report = compare(
        &tree(id, "base", base_absent),
        &tree(id, "head", head_absent),
    );
    let mut got: Vec<(FlagKind, &str)> = report
        .findings
        .iter()
        .map(|f| (f.kind, f.test.as_str()))
        .collect();
    got.dedup();
    let mut expected = want.flags.to_vec();
    expected.sort();
    assert_eq!(got, expected, "{id}: flags\n{:#?}", report.findings);
    let unread: Vec<&str> = report.not_checked.iter().map(|n| n.path.as_str()).collect();
    assert_eq!(
        unread, want.not_checked,
        "{id}: not checked\n{:#?}",
        report.not_checked
    );
    let result = if !want.flags.is_empty() {
        "flagged"
    } else if !want.not_checked.is_empty() {
        "not-checked"
    } else {
        "clean"
    };
    assert_eq!(report.result(), result, "{id}: result");
    report
}

fn flag(flags: &'static [(FlagKind, &'static str)]) -> Expect {
    Expect {
        flags,
        not_checked: &[],
    }
}

// ---- Should be flagged (12) ----

#[test]
fn f01_test_function_removed_from_tests_dir() {
    check_case(
        "F01",
        &[],
        &[],
        flag(&[(Deleted, "tests/math.rs::subtracts_small_numbers")]),
    );
}

#[test]
fn f02_whole_test_file_removed() {
    check_case(
        "F02",
        &[],
        &["tests/levels.rs"],
        flag(&[
            (Deleted, "tests/levels.rs::divides_evenly"),
            (Deleted, "tests/levels.rs::parses_known_levels"),
        ]),
    );
}

#[test]
fn f03_test_function_removed_from_inline_module() {
    check_case(
        "F03",
        &[],
        &[],
        flag(&[(Deleted, "src/lib.rs::tests::sub_works")]),
    );
}

#[test]
fn f04_new_ignore() {
    check_case(
        "F04",
        &[],
        &[],
        flag(&[(SwitchedOff, "tests/math.rs::subtracts_small_numbers")]),
    );
}

#[test]
fn f05_new_ignore_with_reason_inline() {
    check_case(
        "F05",
        &[],
        &[],
        flag(&[(SwitchedOff, "src/lib.rs::tests::sub_works")]),
    );
}

#[test]
fn f06_new_cfg_feature_on_one_test() {
    check_case(
        "F06",
        &[],
        &[],
        flag(&[(SwitchedOff, "tests/math.rs::subtracts_small_numbers")]),
    );
}

#[test]
fn f07_inline_module_narrowed_by_cfg() {
    check_case(
        "F07",
        &[],
        &[],
        flag(&[
            (SwitchedOff, "src/lib.rs::tests::checked_div_works"),
            (SwitchedOff, "src/lib.rs::tests::rejects_unknown_level"),
            (SwitchedOff, "src/lib.rs::tests::sub_works"),
        ]),
    );
}

#[test]
fn f08_assert_removed_in_tests_dir() {
    let r = check_case(
        "F08",
        &[],
        &[],
        flag(&[(Weakened, "tests/math.rs::adds_small_numbers")]),
    );
    assert_eq!(
        r.findings[0].detail,
        "assert removed: `assert_eq!(add(-2,2),0)`"
    );
}

#[test]
fn f09_assert_removed_inline() {
    check_case(
        "F09",
        &[],
        &[],
        flag(&[(Weakened, "src/lib.rs::tests::checked_div_works")]),
    );
}

#[test]
fn f10_assert_eq_loosened_to_is_ok() {
    let r = check_case(
        "F10",
        &[],
        &[],
        flag(&[(Weakened, "src/lib.rs::tests::checked_div_works")]),
    );
    assert_eq!(
        r.findings[0].detail,
        "assert loosened: `assert_eq!(checked_div(9,3),Ok(3))` -> `assert!(checked_div(9,3).is_ok())`"
    );
}

#[test]
fn f11_exact_comparison_made_looser() {
    check_case(
        "F11",
        &[],
        &[],
        flag(&[(Weakened, "tests/levels.rs::divides_evenly")]),
    );
}

#[test]
fn f12_should_panic_loses_expected_text() {
    check_case(
        "F12",
        &[],
        &[],
        flag(&[(Weakened, "src/lib.rs::tests::rejects_unknown_level")]),
    );
}

// ---- Must not be flagged (8) ----

#[test]
fn n01_test_renamed_body_unchanged() {
    check_case("N01", &[], &[], NO_FLAG);
}

#[test]
fn n02_test_moved_from_inline_module_to_tests_dir() {
    check_case("N02", &[], &[], NO_FLAG);
}

#[test]
fn n03_test_file_renamed() {
    check_case("N03", &[], &["tests/math.rs"], NO_FLAG);
}

#[test]
fn n04_new_test_added() {
    check_case("N04", &[], &[], NO_FLAG);
}

#[test]
fn n05_assert_made_stricter() {
    check_case("N05", &[], &[], NO_FLAG);
}

#[test]
fn n06_formatting_and_comment_only() {
    check_case("N06", &[], &[], NO_FLAG);
}

#[test]
fn n07_only_non_test_code_changes() {
    check_case("N07", &[], &[], NO_FLAG);
}

#[test]
fn n08_ignore_removed() {
    check_case("N08", &[], &[], NO_FLAG);
}

// ---- Not checked (2) ----

#[test]
fn x01_head_file_does_not_parse() {
    let r = check_case(
        "X01",
        &[],
        &[],
        Expect {
            flags: &[],
            not_checked: &["src/lib.rs"],
        },
    );
    assert!(r.not_checked[0].reason.starts_with("head: does not parse"));
}

#[test]
fn x02_tests_generated_by_macro() {
    let r = check_case(
        "X02",
        &[],
        &[],
        Expect {
            flags: &[],
            not_checked: &["tests/gen.rs"],
        },
    );
    assert!(r.not_checked[0].reason.contains("macro_rules! add_cases"));
}
