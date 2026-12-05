#![cfg(feature = "lrc")]

use std::time::Duration;

use mlyr::{LineKind, Lrc, LyricsConverter};

#[test]
fn test_lrc_spl_eslyric_and_elrc() {
    let input = "\
// Comment line
[ti:Never Gonna Give You Up]
[ar:Rick Astley]
[al:Whenever You Need Somebody]
[length:03:33]
[offset:500]
[00:18.00][00:22.00]We're no strangers to love
[00:43.00]v1:<00:43.00>Never <00:43.50>gonna <00:44.00>give <00:44.50>you <00:45.00>up [bg:<00:44.80>(Give <00:45.30>you <00:45.80>up)]
[00:46.00]Never[00:46.30] gonna[00:46.60] let you down
";

    let mlyr = Lrc::to_mlyr(Lrc(input.to_string())).unwrap();
    let meta = mlyr.metadata().unwrap();
    assert_eq!(meta.title.as_deref(), Some("Never Gonna Give You Up"));
    assert_eq!(meta.artist.as_deref(), Some("Rick Astley"));
    assert_eq!(meta.album.as_deref(), Some("Whenever You Need Somebody"));

    assert_eq!(mlyr.lyrics().lines.len(), 5);
    assert_eq!(mlyr.lyrics().lines[0].offset, Duration::from_millis(18500));
    assert!(mlyr.lyrics().lines.iter().any(|l| l.is_bg()));

    let exported = Lrc::from_mlyr(mlyr).unwrap();
    assert!(exported.as_str().contains("[ti:Never Gonna Give You Up]"));
}

#[test]
fn test_lrc_parenthesized_bg_promotion() {
    let input = "\
[00:43.00]Never gonna give you up
[00:45.00](Give you up)
";
    let mlyr = Lrc::to_mlyr(Lrc(input.to_string())).unwrap();
    assert_eq!(mlyr.lines().len(), 2);
    assert_eq!(mlyr.lines()[0].kind, LineKind::Main);
    assert_eq!(mlyr.lines()[1].kind, LineKind::Background);
}

#[test]
fn test_lrc_empty_line_closes_previous_and_is_skipped() {
    let input = "\
[00:10.00]First line
[00:12.50]
[00:20.00]Second line
[00:22.00]<00:22.50>
";
    let mlyr = Lrc::to_mlyr(Lrc(input.to_string())).unwrap();
    assert_eq!(mlyr.lines().len(), 2);
    assert_eq!(mlyr.lines()[0].duration, Duration::from_millis(2500));
    assert_eq!(mlyr.lines()[1].duration, Duration::from_secs(2));
}
