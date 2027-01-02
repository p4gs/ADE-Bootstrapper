use demo_calc::{add, sub};

#[test]
fn adds_small_numbers() {
    assert_eq!(add(2, 3), 5);
}

#[test]
fn subtracts_small_numbers() {
    assert_eq!(sub(5, 3), 2);
}
