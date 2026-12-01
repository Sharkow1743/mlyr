use std::time::Duration;

use mlyr::SignedTimestamp;
use mlyr::format::timestamp::{format_position, format_short_duration, parse_timestamp};

#[test]
fn test_parse_timestamp_valid() {
    assert_eq!(parse_timestamp("").unwrap(), Duration::ZERO);
    assert_eq!(parse_timestamp("0").unwrap(), Duration::ZERO);
    assert_eq!(parse_timestamp("5").unwrap(), Duration::from_secs(5));
    assert_eq!(parse_timestamp("5.5").unwrap(), Duration::from_millis(5500));
    assert_eq!(
        parse_timestamp("01:23.456").unwrap(),
        Duration::from_millis(83456)
    );
    assert_eq!(parse_timestamp("2:00").unwrap(), Duration::from_secs(120));
}

#[test]
fn test_parse_timestamp_errors() {
    assert!(parse_timestamp("1:02:03").is_err());
    assert!(parse_timestamp("1:60").is_err());
    assert!(parse_timestamp("abc").is_err());
    assert!(parse_timestamp(":30").is_err());
}

#[test]
fn test_format_timestamps() {
    assert_eq!(format_position(Duration::ZERO), "00:00");
    assert_eq!(format_position(Duration::from_millis(65120)), "01:05.12");
    assert_eq!(format_position(Duration::from_millis(65123)), "01:05.123");

    assert_eq!(format_short_duration(Duration::from_secs(5)), "5");
    assert_eq!(format_short_duration(Duration::from_millis(5200)), "5.2");
    assert_eq!(format_short_duration(Duration::from_millis(65000)), "1:05");
}

#[test]
fn test_signed_timestamp() {
    let pos = SignedTimestamp::parse("+01:30").unwrap();
    assert!(!pos.negative);
    assert_eq!(pos.magnitude, Duration::from_secs(90));

    let neg = SignedTimestamp::parse("-2.5").unwrap();
    assert!(neg.negative);
    assert_eq!(neg.magnitude, Duration::from_millis(2500));
}
