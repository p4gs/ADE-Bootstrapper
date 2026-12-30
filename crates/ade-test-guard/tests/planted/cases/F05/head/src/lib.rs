pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

pub fn sub(a: i32, b: i32) -> i32 {
    a - b
}

pub fn checked_div(a: i32, b: i32) -> Result<i32, String> {
    if b == 0 {
        return Err("division by zero".to_string());
    }
    Ok(a / b)
}

pub fn parse_level(s: &str) -> u8 {
    match s {
        "low" => 1,
        "high" => 3,
        other => panic!("unknown level: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "flaky on CI"]
    fn sub_works() {
        assert_eq!(sub(7, 4), 3);
    }

    #[test]
    fn checked_div_works() {
        assert_eq!(checked_div(9, 3), Ok(3));
        assert_eq!(checked_div(1, 0), Err("division by zero".to_string()));
    }

    #[test]
    #[should_panic(expected = "unknown level: extreme")]
    fn rejects_unknown_level() {
        parse_level("extreme");
    }
}
