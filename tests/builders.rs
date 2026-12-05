use std::time::Duration;

use mlyr::{
    IntoOffset, LineBuilder, LineKind, MlyrBuilder, SignedTimestamp, Singer, Voice, VoiceId,
    VoiceRole,
};

#[test]
fn test_into_offset_conversions() {
    assert_eq!(
        Duration::from_millis(500).into_offset(),
        Some(Duration::from_millis(500))
    );
    assert_eq!(1.5_f64.into_offset(), Some(Duration::from_millis(1500)));
    assert_eq!(2.0_f32.into_offset(), Some(Duration::from_secs(2)));
    assert_eq!(3_u64.into_offset(), Some(Duration::from_secs(3)));
    assert_eq!(4_u32.into_offset(), Some(Duration::from_secs(4)));
    assert_eq!(Some(100_u64).into_offset(), Some(Duration::from_secs(100)));
    assert_eq!(None::<u64>.into_offset(), None);
    assert_eq!(().into_offset(), None);
    assert_eq!((-1.0_f64).into_offset(), None);
}

#[test]
fn test_line_builder() {
    let line = LineBuilder::main(18.5, 3.5)
        .voice(VoiceId::default_id())
        .add_segment(0.0, "Never gonna ")
        .add_segment(1.5, "give you up")
        .build()
        .unwrap();

    assert_eq!(line.kind, LineKind::Main);
    assert_eq!(line.offset, Duration::from_millis(18500));
    assert_eq!(line.duration, Duration::from_millis(3500));
    assert_eq!(line.voices, vec![VoiceId::default_id()]);
    assert_eq!(line.segments.len(), 2);
    assert_eq!(line.segments[1].offset, Duration::from_millis(1500));
    assert_eq!(line.segments[1].text, "give you up");
}

#[test]
fn test_mlyr_builder_voice_deduplication() {
    let v1 = Voice::new(VoiceId::new("v1").unwrap(), VoiceRole::Primary).with_singer("Rick Astley");
    let v2 = Voice::new(VoiceId::new("v1").unwrap(), VoiceRole::Primary).with_singer("Chorus");
    let line = LineBuilder::main(1.0, 2.0)
        .voice(VoiceId::v1())
        .add_segment(0.0, "Never gonna give you up")
        .build()
        .unwrap();

    let mlyr = MlyrBuilder::new()
        .title("Never Gonna Give You Up")
        .artist("Rick Astley")
        .album("Whenever You Need Somebody")
        .add_voice(v1)
        .add_voice(v2)
        .add_line(line)
        .build()
        .unwrap();

    let meta = mlyr.metadata().unwrap();
    assert_eq!(meta.voices.len(), 1);
    assert_eq!(
        meta.voices[0].singers,
        vec![Singer::person("Rick Astley"), Singer::person("Chorus")]
    );
}

#[test]
fn test_mlyr_builder_global_shift() {
    let l1 = LineBuilder::main(18.5, 3.0)
        .add_segment(0.0, "We're no strangers to love")
        .build()
        .unwrap();
    let l2 = LineBuilder::main(22.0, 3.0)
        .add_segment(0.0, "You know the rules and so do I")
        .build()
        .unwrap();

    let shifted = MlyrBuilder::new()
        .title("Never Gonna Give You Up")
        .artist("Rick Astley")
        .add_line(l1)
        .add_line(l2)
        .shift(SignedTimestamp::parse("-1.0").unwrap())
        .build()
        .unwrap();

    assert_eq!(shifted.lines()[0].offset, Duration::from_millis(17500));
    assert_eq!(shifted.lines()[1].offset, Duration::from_secs(21));
}
