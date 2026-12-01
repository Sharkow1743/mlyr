#![cfg(feature = "lyricify")]

use mlyr::{LyricifyLines, LyricifyQuickExport, LyricifySyllable, LyricsConverter};

#[test]
fn test_lyricify_syllable_and_quick_export() {
    let lys = "\
[type:LyricifySyllable]
[ti:Never Gonna Give You Up]
[ar:Rick Astley]
[4]Ne(43000,300)ver (43300,400)gon(43700,300)na (44000,400)give (44400,400)you (44800,300)up(45100,500)
[7](Give you up)(45600,900)
";

    let mlyr = LyricifySyllable::to_mlyr(LyricifySyllable(lys.to_string())).unwrap();
    assert_eq!(mlyr.lyrics().lines.len(), 2);
    assert!(mlyr.lyrics().lines[1].is_bg());

    let lqe = LyricifyQuickExport::from_mlyr(mlyr.clone()).unwrap();
    let back = LyricifyQuickExport::to_mlyr(lqe).unwrap();
    assert_eq!(mlyr, back);
}

#[test]
fn test_lyricify_lines() {
    let lyl = "\
[type:LyricifyLines]
[ti:Never Gonna Give You Up]
[ar:Rick Astley]
[43000,46000]Never gonna give you up
[46500,48000](Give you up)
";

    let mlyr = LyricifyLines::to_mlyr(LyricifyLines(lyl.to_string())).unwrap();
    assert_eq!(mlyr.lines().len(), 2);
    assert!(mlyr.lines()[1].is_bg());

    let exported = LyricifyLines::from_mlyr(mlyr.clone()).unwrap();
    let reimported = LyricifyLines::to_mlyr(exported).unwrap();
    assert_eq!(mlyr, reimported);
}
