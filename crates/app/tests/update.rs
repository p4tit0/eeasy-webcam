use eeasy_app::update::{verify, Release};

const KEY: &str = include_str!("fixture.pub");
const SIGNATURE: &str = include_str!("fixture.minisig");

#[test]
fn only_the_signed_file_of_that_version_is_accepted() {
    assert_eq!(verify(b"program", SIGNATURE, "v9.9.9", KEY), Ok(()));
    assert!(verify(b"other program", SIGNATURE, "v9.9.9", KEY).is_err());
    assert!(verify(b"program", SIGNATURE, "v10.0.0", KEY).is_err());
    assert!(verify(b"program", "rubbish", "v9.9.9", KEY).is_err());
}

#[test]
fn versions_are_compared_by_number() {
    let release = |tag: &str| Release {
        tag_name: tag.to_string(),
        assets: Vec::new(),
    };
    assert!(release("v0.10.0").newer_than("0.9.1"));
    assert!(!release("v0.2.0").newer_than("0.2.0"));
    assert!(!release("v0.1.0").newer_than("0.2.0"));
    assert!(!release("latest").newer_than("0.2.0"));
}
