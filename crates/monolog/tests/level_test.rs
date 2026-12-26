//! LevelTest.php at monolog/monolog 3.14.0.
//!
//! Upstream: monolog/monolog tests/Monolog/LevelTest.php

use php2rs_seldaek_monolog::Level;
use rstest::rstest;

#[rstest]
#[case::debug(7, Level::Debug)]
#[case::info(6, Level::Info)]
#[case::notice(5, Level::Notice)]
#[case::warning(4, Level::Warning)]
#[case::error(3, Level::Error)]
#[case::critical(2, Level::Critical)]
#[case::alert(1, Level::Alert)]
#[case::emergency(0, Level::Emergency)]
fn testRfc5424Mapping(#[case] rfc5424_level: i64, #[case] level: Level) {
    assert_eq!(
        (rfc5424_level, level),
        (
            level.to_rfc5424_level(),
            Level::from_rfc5424_level(rfc5424_level).unwrap()
        )
    );
}

#[test]
fn testFromRFC5424LevelRejectsOutOfRange() {
    let thrown = Level::from_rfc5424_level(8).unwrap_err();
    assert_eq!("InvalidArgumentException", thrown.class);
    let message = thrown.message.to_string();
    assert!(
        message.contains(r#"RFC 5424 level "8" is not defined"#),
        "{message}"
    );
}
