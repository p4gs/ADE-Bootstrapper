use demo_calc::add;

macro_rules! add_cases {
    ($($name:ident: $a:expr, $b:expr => $want:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(add($a, $b), $want);
            }
        )*
    };
}

add_cases! {
    one_plus_one: 1, 1 => 2;
    two_plus_three: 2, 3 => 5;
}
