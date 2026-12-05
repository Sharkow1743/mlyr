mod deserialize;
mod serialize;

use std::path::Path;
use std::str::FromStr;

use crate::convert::{ConversionError, LyricsConverter};
use crate::define_lyrics_type;
use crate::format::FormatError;
use crate::model::Mlyr;

define_lyrics_type!(
    /// Canonical MLYR QIML representation
    pub struct MlyrQiml;
);

impl Mlyr {
    /// Parses a MLYR QIML document into a validated [`Mlyr`] model
    pub fn from_qiml(qiml_str: &str) -> Result<Self, FormatError> {
        deserialize::parse_qiml(qiml_str)
    }

    /// Serializes this [`Mlyr`] model into compact MLYR QIML
    pub fn to_qiml(&self) -> Result<String, FormatError> {
        serialize::serialize_qiml(self, true)
    }

    /// Serializes this [`Mlyr`] model into formatted MLYR QIML
    pub fn to_qiml_formatted(&self) -> Result<String, FormatError> {
        serialize::serialize_qiml(self, false)
    }

    /// Reads and parses a `.mlyr` (MLYR QIML) file into a validated [`Mlyr`] model
    pub fn from_qiml_file<P: AsRef<Path>>(path: P) -> Result<Self, FormatError> {
        let content = std::fs::read_to_string(path)?;
        Self::from_qiml(&content)
    }

    /// Serializes this [`Mlyr`] model as compact MLYR QIML and writes it to a `.mlyr` file
    pub fn to_qiml_file<P: AsRef<Path>>(&self, path: P) -> Result<(), FormatError> {
        let qiml = self.to_qiml()?;
        std::fs::write(path, qiml)?;
        Ok(())
    }

    /// Serializes this [`Mlyr`] model as formatted MLYR QIML and writes it to a `.mlyr` file
    pub fn to_qiml_file_formatted<P: AsRef<Path>>(&self, path: P) -> Result<(), FormatError> {
        let qiml = self.to_qiml_formatted()?;
        std::fs::write(path, qiml)?;
        Ok(())
    }
}

impl FromStr for Mlyr {
    type Err = FormatError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_qiml(s)
    }
}

impl LyricsConverter for MlyrQiml {
    fn to_mlyr(qiml: Self) -> Result<Mlyr, ConversionError> {
        Ok(Mlyr::from_qiml(&qiml.0)?)
    }

    fn from_mlyr(mlyr: Mlyr) -> Result<Self, ConversionError> {
        Ok(MlyrQiml(mlyr.to_qiml()?))
    }

    fn from_mlyr_formatted(mlyr: Mlyr) -> Result<Self, ConversionError> {
        Ok(MlyrQiml(mlyr.to_qiml_formatted()?))
    }
}
