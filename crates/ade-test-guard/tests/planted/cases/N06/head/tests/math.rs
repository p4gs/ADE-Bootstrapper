use demo_calc::{add, sub};

// Basic addition, including a zero result.
#[test]
fn adds_small_numbers() { assert_eq!(add(2, 3), 5); assert_eq!(add(-2, 2), 0); }

#[test]
fn subtracts_small_numbers() {
    // 5 - 3
    assert_eq!(
        sub(5, 3),
        2
    );
}
