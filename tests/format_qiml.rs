#![cfg(feature = "qiml")]

use std::time::Duration;

use mlyr::Mlyr;
use mlyr::model::{AgentKind, LineKind, Singer, VoiceRole};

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
fn test_qiml_voices_inheritance_and_group_lines() {
    let input = r#"!mlyr
metadata [
	voice id="v1" role=primary kind=person | IRL Person
	voice id="v1" kind=character | Character Name
	voice id="v2" kind=character role=secondary | Second Character
	voice id="narrator" kind=character role=tertiary | Narrator
	source kind="provider" name="unison" | https://example.com
]
lyrics [
	line offset="1" duration="1" voice="v1 v2" | Group line
	line offset="2" duration="1" voice="v1" | Solo 1
	line offset="3" duration="1" voice="v2" | Solo 2
	line offset="4" duration="1" voice="narrator" | Narrator line
]
"#;

    let mlyr = Mlyr::from_qiml(input).unwrap();
    let meta = mlyr.metadata().unwrap();
    assert_eq!(meta.voices.len(), 3);
    assert_eq!(meta.voices[0].role, VoiceRole::Primary);
    assert_eq!(
        meta.voices[0].singers,
        vec![
            Singer::new("IRL Person", AgentKind::Person),
            Singer::new("Character Name", AgentKind::Character),
        ]
    );
    assert_eq!(meta.voices[1].role, VoiceRole::Secondary);
    assert_eq!(meta.voices[2].role, VoiceRole::Tertiary);
    assert_eq!(mlyr.lines()[0].voices.len(), 2);
    assert!(mlyr.lines()[0].is_group());

    let serialized = mlyr.to_qiml_formatted().unwrap();
    assert!(!serialized.contains("voices ["));
    assert!(serialized.contains("kind=\"provider\""));
    let reparsed = Mlyr::from_qiml(&serialized).unwrap();
    assert_eq!(mlyr, reparsed);
}

#[test]
fn test_qiml_strict_rejections() {
    // Unknown parameter on metadata (title, artist, album, length must be sub-nodes)
    for param in [
        r#"metadata title="Song" []"#,
        r#"metadata artist="Artist" []"#,
        r#"metadata album="Album" []"#,
        r#"metadata length="03:00" []"#,
    ] {
        let err = Mlyr::from_qiml(param).unwrap_err().to_string();
        assert!(err.contains("Unknown parameter"), "unexpected err: {err}");
    }

    // Legacy `voices` container disallowed
    let legacy_voices = "metadata [\n\tvoices [\n\t\tprimary id=\"v1\" | A\n\t]\n]\nlyrics [\n\tline duration=\"1\" | Hi\n]";
    assert!(Mlyr::from_qiml(legacy_voices).is_err());

    // `singer` param disallowed on voice
    let singer_param = "metadata [\n\tvoice id=\"v1\" role=primary singer=\"A\"\n]\nlyrics [\n\tline duration=\"1\" voice=\"v1\" | Hi\n]";
    assert!(Mlyr::from_qiml(singer_param).is_err());

    // `source type="..."` disallowed (only `kind`)
    let source_type = "metadata [\n\tsource type=\"by\" name=\"Me\"\n]";
    assert!(Mlyr::from_qiml(source_type).is_err());

    // Dynamic values must be quoted
    let unquoted_voice_id = "metadata [\n\tvoice id=v1 role=primary | A\n]\nlyrics [\n\tline duration=\"1\" voice=\"v1\" | Hi\n]";
    assert!(Mlyr::from_qiml(unquoted_voice_id).is_err());

    let unquoted_source_kind = "metadata [\n\tsource kind=provider name=\"Unison\"\n]";
    assert!(Mlyr::from_qiml(unquoted_source_kind).is_err());

    let unquoted_line_voice = "metadata [\n\tvoice id=\"v1\" role=primary | A\n]\nlyrics [\n\tline duration=\"1\" voice=v1 | Hi\n]";
    assert!(Mlyr::from_qiml(unquoted_line_voice).is_err());

    // Empty lines disallowed
    let empty_line = "lyrics [\n\tline duration=\"1\" |\n]";
    assert!(Mlyr::from_qiml(empty_line).is_err());
    let empty_node = "lyrics [\n\tline duration=\"1\"\n]";
    assert!(Mlyr::from_qiml(empty_node).is_err());
}

#[test]
fn test_qiml_invalid_header() {
    let input = "!invalid\nmetadata [\n\ttitle | Never Gonna Give You Up\n]";
    assert!(Mlyr::from_qiml(input).is_err());
}
