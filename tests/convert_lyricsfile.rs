#![cfg(feature = "lyricsfile")]

use mlyr::{LyricsConverter, Lyricsfile};

#[test]
fn test_lyricsfile_yaml_roundtrip() {
    let yaml = "\
version: '1.0'
metadata:
  title: 'Never Gonna Give You Up'
  artist: 'Rick Astley'
  duration_ms: 213000
lines:
  - text: 'Never gonna give you up'
    start_ms: 43000
    end_ms: 46500
    words:
      - text: 'Never '
        start_ms: 43000
        end_ms: 43500
      - text: 'gonna '
        start_ms: 43500
        end_ms: 44000
      - text: 'give you up'
        start_ms: 44000
        end_ms: 46500
";

    let mlyr = Lyricsfile::to_mlyr(Lyricsfile(yaml.to_string())).unwrap();
    assert_eq!(mlyr.lyrics().lines[0].segments.len(), 3);

    let exported = Lyricsfile::from_mlyr(mlyr.clone()).unwrap();
    let reimported = Lyricsfile::to_mlyr(exported).unwrap();
    assert_eq!(mlyr, reimported);
}
