use std::time::Duration;

use crate::format::FormatError;
use crate::format::inline_text::parse_qiml_inline_text;
use crate::format::normalize::{RawLine, RawMetadata, RawMlyr, RawVoiceDecl, normalize_raw_mlyr};
use crate::format::timestamp::{SignedTimestamp, parse_timestamp};
use crate::model::{LineKind, Mlyr, Source, VoiceRole};
use qiml::model::{Document, NodeBody};

pub(crate) fn parse_qiml(input: &str) -> Result<Mlyr, FormatError> {
    let doc: Document = qiml::from_str(input)?;

    if let Some(ref header) = doc.header {
        if !header.eq_ignore_ascii_case("mlyr") {
            return Err(FormatError::QimlDeserialize(format!(
                "Invalid document header '!{header}', expected '!mlyr'"
            )));
        }
    }

    let mut metadata = RawMetadata::default();
    let mut raw_lines = Vec::new();
    let mut lyrics_offset: Option<SignedTimestamp> = None;

    for node in doc.nodes {
        match node.name.as_str() {
            "metadata" => {
                if let Some(t) = node.get("title") {
                    metadata.title = Some(t.to_string());
                }
                if let Some(a) = node.get("artist") {
                    metadata.artist = Some(a.to_string());
                }
                if let Some(al) = node.get("album") {
                    metadata.album = Some(al.to_string());
                }
                if let Some(l) = node.get("length") {
                    metadata.length = Some(parse_timestamp(l)?);
                }

                if let NodeBody::Container(children) = node.body {
                    for child in children {
                        match child.name.as_str() {
                            "title" => {
                                metadata.title = child
                                    .body
                                    .value_text()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string);
                            }
                            "artist" => {
                                metadata.artist = child
                                    .body
                                    .value_text()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string);
                            }
                            "album" => {
                                metadata.album = child
                                    .body
                                    .value_text()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string);
                            }
                            "length" => {
                                if let Some(txt) = child.body.value_text() {
                                    metadata.length = Some(parse_timestamp(txt)?);
                                }
                            }
                            "voices" => {
                                if let NodeBody::Container(v_decls) = child.body {
                                    for v_node in v_decls {
                                        let role = match v_node.name.as_str() {
                                            "primary" => VoiceRole::Primary,
                                            "secondary" => VoiceRole::Secondary,
                                            "tertiary" => VoiceRole::Tertiary,
                                            "group" => VoiceRole::Group,
                                            other => {
                                                return Err(FormatError::QimlDeserialize(format!(
                                                    "Unknown voice role '{other}'"
                                                )));
                                            }
                                        };
                                        let id = v_node
                                            .get("id")
                                            .ok_or_else(|| {
                                                FormatError::QimlDeserialize(
                                                    "Voice declaration missing 'id' parameter"
                                                        .to_string(),
                                                )
                                            })?
                                            .to_string();

                                        let singer = match &v_node.body {
                                            NodeBody::Value { text, .. }
                                                if !text.trim().is_empty() =>
                                            {
                                                Some(text.trim().to_string())
                                            }
                                            _ => v_node.get("singer").map(|s| s.to_string()),
                                        };

                                        metadata.voices.push(RawVoiceDecl { id, role, singer });
                                    }
                                }
                            }
                            "source" => {
                                let kind = child
                                    .get("type")
                                    .or_else(|| child.get("kind"))
                                    .ok_or_else(|| {
                                        FormatError::QimlDeserialize(
                                            "Source missing 'type' parameter".to_string(),
                                        )
                                    })?
                                    .to_string();
                                let name = child.get("name").map(|s| s.to_string());
                                let content = match &child.body {
                                    NodeBody::Value { text, .. } if !text.trim().is_empty() => {
                                        Some(text.trim().to_string())
                                    }
                                    _ => None,
                                };
                                metadata.sources.push(Source {
                                    kind,
                                    name,
                                    content,
                                });
                            }
                            _ => {}
                        }
                    }
                }
            }
            "lyrics" => {
                if let Some(offset_str) = node.get("offset") {
                    lyrics_offset = Some(SignedTimestamp::parse(offset_str)?);
                }

                if let NodeBody::Container(line_nodes) = node.body {
                    for l_node in line_nodes {
                        let kind = match l_node.name.as_str() {
                            "line" => LineKind::Main,
                            "bg" => LineKind::Background,
                            other => {
                                return Err(FormatError::QimlDeserialize(format!(
                                    "Unknown lyric line '{other}', expected 'line' or 'bg'"
                                )));
                            }
                        };

                        let offset = match l_node.get("offset") {
                            Some(s) => parse_timestamp(s)?,
                            None => Duration::ZERO,
                        };

                        let dur_str = l_node.get("duration").ok_or_else(|| {
                            FormatError::QimlDeserialize(format!(
                                "Line at {offset:?} missing 'duration' parameter"
                            ))
                        })?;
                        let duration = parse_timestamp(dur_str)?;

                        let voice = l_node.get("voice").map(|s| s.to_string());

                        let (text, footer) = match &l_node.body {
                            NodeBody::Value { text, footer } => (text.as_str(), footer.as_deref()),
                            NodeBody::Empty => ("", None),
                            _ => {
                                return Err(FormatError::QimlDeserialize(
                                    "Lyric line cannot be a container".to_string(),
                                ));
                            }
                        };

                        let segments = parse_qiml_inline_text(text, footer)?;

                        raw_lines.push(RawLine {
                            kind,
                            offset,
                            duration,
                            voice,
                            segments,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    let raw = RawMlyr {
        metadata,
        lyrics_offset,
        lines: raw_lines,
    };

    normalize_raw_mlyr(raw)
}
