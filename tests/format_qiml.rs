#![cfg(feature = "qiml")]

use std::time::Duration;

use mlyr::Mlyr;
use mlyr::model::LineKind;

#[test]
fn test_qiml_full_roundtrip() {
    let input = r#"!mlyr
metadata [
	title | Never Gonna Give You Up
	artist | Rick Astley
	album | Whenever You Need Somebody
]
lyrics [
	line offset="18.5" duration="3.2" :
		We're ~no ~stran~gers ~to ~love
		@ 0.4 0.8 1.4 1.9 2.4
	bg offset="21" duration="2" | ~(Give ~you ~up)
		@ 0 0.6 1.2
]
"#;

    let mlyr = Mlyr::from_qiml(input).unwrap();
    assert_eq!(mlyr.lines().len(), 2);

    let l1 = &mlyr.lines()[0];
    assert_eq!(l1.kind, LineKind::Main);
    assert_eq!(l1.offset, Duration::from_millis(18500));
    assert_eq!(l1.duration, Duration::from_millis(3200));
    assert_eq!(l1.segments.len(), 6);

    let l2 = &mlyr.lines()[1];
    assert_eq!(l2.kind, LineKind::Background);
    assert_eq!(l2.offset, Duration::from_secs(21));
    assert_eq!(l2.duration, Duration::from_secs(2));
    assert_eq!(l2.segments.len(), 3);
    assert_eq!(l2.segments[0].offset, Duration::ZERO);
    assert_eq!(l2.segments[0].text, "(Give ");
    assert_eq!(l2.segments[1].offset, Duration::from_millis(600));
    assert_eq!(l2.segments[1].text, "you ");
    assert_eq!(l2.segments[2].offset, Duration::from_millis(1200));
    assert_eq!(l2.segments[2].text, "up)");

    let formatted = mlyr.to_qiml_formatted().unwrap();
    let reparsed = Mlyr::from_qiml(&formatted).unwrap();
    assert_eq!(mlyr, reparsed);

    let compact = mlyr.to_qiml().unwrap();
    let reparsed_compact = Mlyr::from_qiml(&compact).unwrap();
    assert_eq!(mlyr, reparsed_compact);
}

#[test]
fn test_qiml_invalid_header() {
    let input = "!invalid\nmetadata [ title | Never Gonna Give You Up ]";
    assert!(Mlyr::from_qiml(input).is_err());
}
