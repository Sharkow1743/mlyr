#![cfg(feature = "ttml")]

use mlyr::{LyricsConverter, Ttml};

#[test]
fn test_apple_music_and_amll_ttml() {
    let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xmlns:itunes="http://music.apple.com/lyric-ttml-internal" xmlns:amll="http://www.example.com/ns/amll" itunes:timing="Word">
  <head>
    <metadata>
      <ttm:agent type="person" xml:id="v1"><ttm:name>Rick Astley</ttm:name></ttm:agent>
      <ttm:agent type="person" xml:id="v2"/>
      <amll:meta key="musicName" value="Never Gonna Give You Up"/>
      <amll:meta key="artists" value="Rick Astley"/>
      <amll:meta key="album" value="Whenever You Need Somebody"/>
    </metadata>
  </head>
  <body dur="03:33.000">
    <div begin="00:18.000" end="00:50.000">
      <p begin="00:43.000" end="00:46.000" ttm:agent="v1">
        <span begin="00:43.000" end="00:43.500">Never</span> <span begin="00:43.500" end="00:44.000">gonna</span> <span begin="00:44.000" end="00:44.500">give</span> <span begin="00:44.500" end="00:45.000">you</span> <span begin="00:45.000" end="00:46.000">up</span>
        <span ttm:role="x-bg" begin="00:44.500" end="00:46.000"><span begin="00:44.500" end="00:45.500">(Give you up)</span></span>
      </p>
      <p begin="00:46.000" end="00:49.000" ttm:agent="v2">
        <span begin="00:46.000" end="00:47.000">Never</span> <span begin="00:47.000" end="00:48.000">gonna</span> <span begin="00:48.000" end="00:49.000">let you down</span>
      </p>
    </div>
  </body>
</tt>"#;

    let mlyr = Ttml::to_mlyr(Ttml(xml.to_string())).unwrap();
    let meta = mlyr.metadata().unwrap();
    assert_eq!(meta.title.as_deref(), Some("Never Gonna Give You Up"));
    assert_eq!(meta.artist.as_deref(), Some("Rick Astley"));
    assert_eq!(meta.voices.len(), 2);
    assert_eq!(mlyr.lyrics().lines.len(), 3);

    let exported = Ttml::from_mlyr_formatted(mlyr).unwrap();
    let roundtrip = Ttml::to_mlyr(exported).unwrap();
    assert_eq!(roundtrip.lyrics().lines.len(), 3);
}
