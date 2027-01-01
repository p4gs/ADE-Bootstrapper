use demo_calc::{add, sub};

#[test]
fn adds_small_numbers() {
    assert_eq!(add(2, 3), 5);
    assert_eq!(add(-2, 2), 0);
}

#[cfg(feature = "legacy")]
#[test]
fn subtracts_small_numbers() {
    assert_eq!(sub(5, 3), 2);
}
