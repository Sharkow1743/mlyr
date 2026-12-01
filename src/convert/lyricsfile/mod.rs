mod parse;
mod schema;
mod serialize;

use crate::model::Mlyr;
use crate::{ConversionError, LyricsConverter, define_lyrics_type};

define_lyrics_type!(
    /// Open YAML-based Lyricsfile 1.0 format (`.lyricsfile.yaml`)
    pub struct Lyricsfile;
);

impl LyricsConverter for Lyricsfile {
    fn to_mlyr(lyricsfile: Self) -> Result<Mlyr, ConversionError> {
        parse::parse_lyricsfile(&lyricsfile.0)
    }

    fn from_mlyr(mlyr: Mlyr) -> Result<Self, ConversionError> {
        serialize::serialize_lyricsfile(&mlyr).map(Lyricsfile)
    }
}
