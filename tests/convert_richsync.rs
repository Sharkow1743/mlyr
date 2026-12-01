#![cfg(feature = "richsync")]

use std::time::Duration;

use mlyr::{LyricsConverter, Richsync};

#[test]
fn test_richsync_roundtrip() {
    let json = r#"[
  {
    "ts": 43.0,
    "te": 46.5,
    "l": [
      { "c": "Never ", "o": 0.0 },
      { "c": "gonna ", "o": 0.5 },
      { "c": "give ", "o": 1.0 },
      { "c": "you ", "o": 1.5 },
      { "c": "up", "o": 2.0 }
    ],
    "x": "Never gonna give you up"
  }
]"#;

    let mlyr = Richsync::to_mlyr(Richsync(json.to_string())).unwrap();
    assert_eq!(mlyr.lines().len(), 1);

    let line = &mlyr.lines()[0];
    assert_eq!(line.offset, Duration::from_secs(43));
    assert_eq!(line.duration, Duration::from_millis(3500));
    assert_eq!(line.segments.len(), 5);
    assert_eq!(line.segments[4].offset, Duration::from_secs(2));

    let exported = Richsync::from_mlyr(mlyr.clone()).unwrap();
    let reimported = Richsync::to_mlyr(exported).unwrap();
    assert_eq!(mlyr, reimported);
}
