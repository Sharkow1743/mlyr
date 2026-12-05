use std::time::Duration;

use mlyr::validation::ValidationError;
use mlyr::{
    AgentKind, Line, LineKind, Metadata, MlyrBuilder, Segment, Singer, Source, Voice, VoiceId,
    VoiceRole,
};

#[test]
fn empty_document_fails() {
    let res = MlyrBuilder::new().build();
    assert!(matches!(res, Err(ValidationError::EmptyDocument)));
}

#[test]
fn empty_metadata_text_fields_fail() {
    let res = MlyrBuilder::new().title("   ").build();
    assert!(matches!(
        res,
        Err(ValidationError::EmptyMetadataField { field: "title" })
    ));

    let res = MlyrBuilder::new().artist("  ").build();
    assert!(matches!(
        res,
        Err(ValidationError::EmptyMetadataField { field: "artist" })
    ));

    let res = MlyrBuilder::new().album(" ").build();
    assert!(matches!(
        res,
        Err(ValidationError::EmptyMetadataField { field: "album" })
    ));

    let res = MlyrBuilder::new().title("Bad\nTitle").build();
    assert!(matches!(
        res,
        Err(ValidationError::InvalidMetadataField { field: "title", .. })
    ));
}

#[test]
fn non_positive_track_length_fails() {
    let res = MlyrBuilder::new()
        .title("Never Gonna Give You Up")
        .length(Duration::ZERO)
        .build();
    assert!(matches!(res, Err(ValidationError::NonPositiveTrackLength)));
}

#[test]
fn source_validation() {
    let empty_kind = Source::new("  ", Some("Rick Astley Official".into()), None);
    assert!(matches!(
        empty_kind.validate(),
        Err(ValidationError::EmptySourceType)
    ));

    let bad_kind = Source::new("bad kind!", Some("Name".into()), None);
    assert!(matches!(
        bad_kind.validate(),
        Err(ValidationError::InvalidSourceKind { .. })
    ));

    let no_attrib = Source::new("web", None, None);
    assert!(matches!(
        no_attrib.validate(),
        Err(ValidationError::EmptySourceAttribution)
    ));

    let valid = Source::with_name("web", "Rick Astley Official");
    assert!(valid.validate().is_ok());
}

#[test]
fn voice_validation() {
    assert!(matches!(
        VoiceId::new(""),
        Err(ValidationError::EmptyVoiceId)
    ));
    assert!(matches!(
        VoiceId::new("bad id"),
        Err(ValidationError::InvalidVoiceId { .. })
    ));

    let mut empty_singer = Voice::new(VoiceId::new("v1").unwrap(), VoiceRole::Primary);
    empty_singer.singers.push(Singer::person("   "));
    let mut meta = Metadata::default();
    meta.voices.push(empty_singer);
    assert!(matches!(
        meta.validate(),
        Err(ValidationError::EmptyVoiceSinger { .. })
    ));

    let mut meta = Metadata::default();
    for i in 1..=4 {
        meta.voices.push(Voice::new(
            VoiceId::new(format!("v{i}")).unwrap(),
            VoiceRole::Primary,
        ));
    }
    assert!(matches!(
        meta.validate(),
        Err(ValidationError::TooManyVoices { count: 4 })
    ));

    let mut meta_conflict = Metadata::default();
    let v_id = VoiceId::new("v1").unwrap();
    meta_conflict
        .voices
        .push(Voice::new(v_id.clone(), VoiceRole::Primary));
    meta_conflict
        .voices
        .push(Voice::new(v_id, VoiceRole::Secondary));
    assert!(matches!(
        meta_conflict.validate(),
        Err(ValidationError::ConflictingVoiceRole { .. })
    ));

    // Role hierarchy: secondary without primary
    let mut no_primary = Metadata::default();
    no_primary
        .voices
        .push(Voice::new(VoiceId::v2(), VoiceRole::Secondary));
    assert!(matches!(
        no_primary.validate(),
        Err(ValidationError::MissingPrimaryVoice)
    ));

    // Role hierarchy: tertiary without secondary
    let mut no_secondary = Metadata::default();
    no_secondary
        .voices
        .push(Voice::new(VoiceId::v1(), VoiceRole::Primary));
    no_secondary
        .voices
        .push(Voice::new(VoiceId::v3(), VoiceRole::Tertiary));
    assert!(matches!(
        no_secondary.validate(),
        Err(ValidationError::MissingSecondaryVoice)
    ));

    // "default" cannot be secondary
    let mut bad_default = Metadata::default();
    bad_default
        .voices
        .push(Voice::new(VoiceId::v1(), VoiceRole::Primary));
    bad_default
        .voices
        .push(Voice::new(VoiceId::default_id(), VoiceRole::Secondary));
    assert!(matches!(
        bad_default.validate(),
        Err(ValidationError::InvalidDefaultVoiceRole {
            role: VoiceRole::Secondary
        })
    ));

    // Max 4 singers per voice
    let mut too_many_singers = Voice::new(VoiceId::v1(), VoiceRole::Primary);
    for i in 1..=5 {
        too_many_singers
            .singers
            .push(Singer::new(format!("Singer {i}"), AgentKind::Group));
    }
    let mut meta_singers = Metadata::default();
    meta_singers.voices.push(too_many_singers);
    assert!(matches!(
        meta_singers.validate(),
        Err(ValidationError::TooManySingers { count: 5, .. })
    ));
}

#[test]
fn unused_voice_and_voices_without_lyrics_fail() {
    let res = MlyrBuilder::new()
        .add_voice(Voice::primary("v1").unwrap())
        .build();
    assert!(matches!(res, Err(ValidationError::VoicesWithoutLyrics)));

    let res = MlyrBuilder::new()
        .add_voice(Voice::primary("v1").unwrap())
        .add_voice(Voice::secondary("v2").unwrap())
        .add_line(Line {
            kind: LineKind::Main,
            offset: Duration::from_secs(1),
            duration: Duration::from_secs(2),
            voices: vec![VoiceId::v1()],
            segments: vec![Segment {
                offset: Duration::ZERO,
                text: "Solo".into(),
            }],
        })
        .build();
    assert!(matches!(res, Err(ValidationError::UnusedVoice { .. })));
}

#[test]
fn line_validation_errors() {
    let empty_line = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(1),
        duration: Duration::from_secs(2),
        voices: vec![VoiceId::default_id()],
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "   ".into(),
        }],
    };
    assert!(matches!(
        empty_line.validate_local(),
        Err(ValidationError::EmptyLine { .. })
    ));

    let no_voices = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(1),
        duration: Duration::from_secs(2),
        voices: Vec::new(),
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "Hi".into(),
        }],
    };
    assert!(matches!(
        no_voices.validate_local(),
        Err(ValidationError::LineMissingVoices { .. })
    ));

    let dup_voices = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(1),
        duration: Duration::from_secs(2),
        voices: vec![VoiceId::v1(), VoiceId::v1()],
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "Hi".into(),
        }],
    };
    assert!(matches!(
        dup_voices.validate_local(),
        Err(ValidationError::DuplicateLineVoice { .. })
    ));

    let zero_dur = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(18),
        duration: Duration::ZERO,
        voices: vec![VoiceId::default_id()],
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "Never gonna give you up".into(),
        }],
    };
    assert!(matches!(
        zero_dur.validate_local(),
        Err(ValidationError::NonPositiveDuration { .. })
    ));

    let seg_decreasing = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(18),
        duration: Duration::from_secs(5),
        voices: vec![VoiceId::default_id()],
        segments: vec![
            Segment {
                offset: Duration::from_secs(2),
                text: "Never gonna ".into(),
            },
            Segment {
                offset: Duration::from_secs(1),
                text: "give you up".into(),
            },
        ],
    };
    assert!(matches!(
        seg_decreasing.validate_local(),
        Err(ValidationError::SegmentOffsetDecreasing { .. })
    ));

    let seg_oob = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(18),
        duration: Duration::from_secs(2),
        voices: vec![VoiceId::default_id()],
        segments: vec![Segment {
            offset: Duration::from_secs(3),
            text: "Never gonna give you up".into(),
        }],
    };
    assert!(matches!(
        seg_oob.validate_local(),
        Err(ValidationError::SegmentOutOfBounds { .. })
    ));
}

#[test]
fn line_concurrency_and_ordering() {
    let l1 = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(18),
        duration: Duration::from_secs(10),
        voices: vec![VoiceId::default_id()],
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "We're no strangers to love".into(),
        }],
    };
    let l2_nested = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(20),
        duration: Duration::from_secs(3),
        voices: vec![VoiceId::default_id()],
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "You know the rules".into(),
        }],
    };

    let res = MlyrBuilder::new()
        .title("Never Gonna Give You Up")
        .artist("Rick Astley")
        .add_line(l1)
        .add_line(l2_nested)
        .build();
    assert!(matches!(res, Err(ValidationError::MainLineNested { .. })));

    let bg1 = Line {
        kind: LineKind::Background,
        offset: Duration::from_secs(43),
        duration: Duration::from_secs(4),
        voices: vec![VoiceId::default_id()],
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "(Give you up)".into(),
        }],
    };
    let bg2_overlap = Line {
        kind: LineKind::Background,
        offset: Duration::from_secs(45),
        duration: Duration::from_secs(4),
        voices: vec![VoiceId::default_id()],
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "(Ooh give you up)".into(),
        }],
    };

    let res = MlyrBuilder::new()
        .title("Never Gonna Give You Up")
        .artist("Rick Astley")
        .add_line(bg1)
        .add_line(bg2_overlap)
        .build();
    assert!(matches!(res, Err(ValidationError::BgLineOverlap { .. })));
}
