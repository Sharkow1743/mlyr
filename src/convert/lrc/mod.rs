mod inline;
mod parse;
mod serialize;
mod timestamp;

use crate::model::Mlyr;
use crate::{ConversionError, LyricsConverter, define_lyrics_type};

define_lyrics_type!(
    /// Standard LRC, Enhanced LRC (eLRC / LRC A2), ESLyric, Salt Player Lyrics, Apple Music/Musixmatch eLRC, Walaoke LRC
    pub struct Lrc;
);

impl LyricsConverter for Lrc {
    fn to_mlyr(lrc: Self) -> Result<Mlyr, ConversionError> {
        parse::parse_lrc(&lrc.0)
    }

    fn from_mlyr(mlyr: Mlyr) -> Result<Self, ConversionError> {
        serialize::serialize_lrc(&mlyr).map(Lrc)
    }
}
