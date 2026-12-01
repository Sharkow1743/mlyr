mod parse;
mod serialize;
mod time;
mod xml_dom;

use crate::model::Mlyr;
use crate::{ConversionError, LyricsConverter, define_lyrics_type};

define_lyrics_type!(
    /// W3C TTML, Apple Music TTML, boidu / BetterLyrics TTML, and AMLL TTML
    pub struct Ttml;
);

impl LyricsConverter for Ttml {
    fn to_mlyr(ttml: Self) -> Result<Mlyr, ConversionError> {
        parse::parse_ttml(&ttml.0)
    }

    fn from_mlyr(mlyr: Mlyr) -> Result<Self, ConversionError> {
        serialize::serialize_ttml(&mlyr, false).map(Ttml)
    }

    fn from_mlyr_formatted(mlyr: Mlyr) -> Result<Self, ConversionError> {
        serialize::serialize_ttml(&mlyr, true).map(Ttml)
    }
}
