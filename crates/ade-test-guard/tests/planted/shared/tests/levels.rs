use demo_calc::{checked_div, parse_level};

#[test]
fn parses_known_levels() {
    assert_eq!(parse_level("low"), 1);
    assert_eq!(parse_level("high"), 3);
}

#[test]
fn divides_evenly() {
    let q = checked_div(12, 4).unwrap();
    assert!(q == 3);
}
