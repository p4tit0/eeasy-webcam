use eeasy::{describe, parse};

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

#[test]
fn names_and_values_are_parsed() {
    let settings = parse(&words("brightness=-5 mirror=on white-balance-auto=off")).unwrap();
    assert_eq!(settings.brightness, Some(-5));
    assert_eq!(settings.mirror, Some(true));
    assert_eq!(settings.white_balance_auto, Some(0));
    assert_eq!(
        describe(&settings),
        "brightness=-5\nwhite-balance-auto=0\nmirror=on\n"
    );
}

#[test]
fn mistakes_are_reported() {
    for line in ["gamma=1", "brightness", "brightness=x", "mirror=1"] {
        assert!(parse(&words(line)).is_err(), "{line}");
    }
}
