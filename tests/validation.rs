use std::time::Duration;

use mlyr::validation::ValidationError;
use mlyr::{Line, LineKind, Metadata, MlyrBuilder, Segment, Source, Voice, VoiceId, VoiceRole};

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

    let res = MlyrBuilder::new().artist("\t\n").build();
    assert!(matches!(
        res,
        Err(ValidationError::EmptyMetadataField { field: "artist" })
    ));

    let res = MlyrBuilder::new().album(" ").build();
    assert!(matches!(
        res,
        Err(ValidationError::EmptyMetadataField { field: "album" })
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

    let mut empty_singer = Voice::new(VoiceId::new("v1").unwrap(), VoiceRole::Primary);
    empty_singer.singers.push("   ".to_string());
    let mut meta = Metadata::default();
    meta.voices.push(empty_singer);
    assert!(matches!(
        meta.validate(),
        Err(ValidationError::EmptyVoiceSinger { .. })
    ));

    let mut meta = Metadata::default();
    for i in 1..=5 {
        meta.voices.push(Voice::new(
            VoiceId::new(format!("v{i}")).unwrap(),
            VoiceRole::Primary,
        ));
    }
    assert!(matches!(
        meta.validate(),
        Err(ValidationError::TooManyVoices { count: 5 })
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
}

#[test]
fn line_validation_errors() {
    let zero_dur = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(18),
        duration: Duration::ZERO,
        voice: VoiceId::default_id(),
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
        voice: VoiceId::default_id(),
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
        voice: VoiceId::default_id(),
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
        voice: VoiceId::default_id(),
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "We're no strangers to love".into(),
        }],
    };
    let l2_nested = Line {
        kind: LineKind::Main,
        offset: Duration::from_secs(20),
        duration: Duration::from_secs(3),
        voice: VoiceId::default_id(),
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
        voice: VoiceId::default_id(),
        segments: vec![Segment {
            offset: Duration::ZERO,
            text: "(Give you up)".into(),
        }],
    };
    let bg2_overlap = Line {
        kind: LineKind::Background,
        offset: Duration::from_secs(45),
        duration: Duration::from_secs(4),
        voice: VoiceId::default_id(),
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
