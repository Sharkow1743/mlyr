use std::time::Duration;

use mlyr::{
    LineBuilder, Metadata, MlyrBuilder, SignedTimestamp, SyncKind, Voice, VoiceId, VoiceRole,
};

#[test]
fn test_voice_id() {
    let v = VoiceId::new("v1").unwrap();
    assert_eq!(v.as_str(), "v1");
    assert_eq!(&*v, "v1");
    assert!(!v.is_default());

    let def = VoiceId::default_id();
    assert!(def.is_default());
    assert_eq!(def.as_str(), "default");
}

#[test]
fn test_metadata_default_voice_precedence() {
    let mut meta = Metadata::new("Song", "Artist");
    assert_eq!(meta.default_voice(), VoiceId::default_id());

    let v_sec = Voice::new(VoiceId::new("v2").unwrap(), VoiceRole::Secondary);
    meta.voices.push(v_sec);
    assert_eq!(meta.default_voice().as_str(), "v2");

    let v_pri = Voice::new(VoiceId::new("v1").unwrap(), VoiceRole::Primary);
    meta.voices.push(v_pri);
    assert_eq!(meta.default_voice().as_str(), "v1");

    let v_explicit_def = Voice::new(VoiceId::default_id(), VoiceRole::Tertiary);
    meta.voices.push(v_explicit_def);
    assert_eq!(meta.default_voice().as_str(), "default");
}

#[test]
fn test_sync_kind() {
    let empty = MlyrBuilder::new().title("Song").build().unwrap();
    assert_eq!(empty.sync_kind(), SyncKind::None);

    let line_synced = MlyrBuilder::new()
        .title("Song")
        .add_line(
            LineBuilder::main(1.0, 2.0)
                .add_segment(0.0, "Plain line")
                .build()
                .unwrap(),
        )
        .build()
        .unwrap();
    assert_eq!(line_synced.sync_kind(), SyncKind::Line);

    let word_synced = MlyrBuilder::new()
        .title("Song")
        .add_line(
            LineBuilder::main(1.0, 2.0)
                .add_segment(0.0, "Word ")
                .add_segment(0.5, "synced")
                .build()
                .unwrap(),
        )
        .build()
        .unwrap();
    assert_eq!(word_synced.sync_kind(), SyncKind::Word);
}

#[test]
fn test_mlyr_shift_method() {
    let mut mlyr = MlyrBuilder::new()
        .title("Song")
        .length(Duration::from_secs(10))
        .add_line(
            LineBuilder::main(3.0, 2.0)
                .add_segment(0.0, "Line")
                .build()
                .unwrap(),
        )
        .build()
        .unwrap();

    let clamped = mlyr.shift(SignedTimestamp::backward(Duration::from_secs(5)));
    assert_eq!(clamped, Duration::from_secs(3));
    assert_eq!(mlyr.lines()[0].offset, Duration::ZERO);

    let added = mlyr.shift(SignedTimestamp::forward(Duration::from_secs(10)));
    assert_eq!(added, Duration::from_secs(10));
    assert_eq!(mlyr.lines()[0].offset, Duration::from_secs(10));
    assert_eq!(
        mlyr.metadata().unwrap().length,
        Some(Duration::from_secs(12))
    );
}
