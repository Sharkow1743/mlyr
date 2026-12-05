use std::collections::HashSet;
use std::time::Duration;

use crate::format::FormatError;
use crate::format::inline_text::parse_qiml_inline_text;
use crate::format::normalize::{RawLine, RawMetadata, RawMlyr, RawVoiceDecl, normalize_raw_mlyr};
use crate::format::timestamp::{SignedTimestamp, parse_timestamp};
use crate::model::{AgentKind, LineKind, Mlyr, Source, VoiceRole};
use qiml::model::{Document, Node, NodeBody, ParamValue};

pub(crate) fn parse_qiml(input: &str) -> Result<Mlyr, FormatError> {
    let doc: Document = qiml::from_str(input)?;

    match doc.header.as_deref() {
        Some(header) if header.eq_ignore_ascii_case("mlyr") => {}
        Some(header) => {
            return Err(FormatError::QimlDeserialize(format!(
                "Invalid document header '!{header}', expected '!mlyr'"
            )));
        }
        None => {
            return Err(FormatError::QimlDeserialize(
                "Missing required '!mlyr' document header".to_string(),
            ));
        }
    }

    let mut metadata = RawMetadata::default();
    let mut raw_lines = Vec::new();
    let mut lyrics_offset: Option<SignedTimestamp> = None;
    let mut seen_metadata = false;
    let mut seen_lyrics = false;

    for node in doc.nodes {
        match node.name.as_str() {
            "metadata" => {
                if seen_metadata {
                    return Err(FormatError::QimlDeserialize(
                        "Duplicate 'metadata' block".to_string(),
                    ));
                }
                seen_metadata = true;
                reject_unknown_params(&node, &[])?;

                let children = match node.body {
                    NodeBody::Container(children) => children,
                    NodeBody::Empty => Vec::new(),
                    NodeBody::Value { .. } => {
                        return Err(FormatError::QimlDeserialize(
                            "'metadata' cannot have a value body".to_string(),
                        ));
                    }
                };

                let mut seen_title = false;
                let mut seen_artist = false;
                let mut seen_album = false;
                let mut seen_length = false;
                let mut seen_voice_ids: HashSet<String> = HashSet::new();

                for child in children {
                    match child.name.as_str() {
                        "title" => {
                            reject_unknown_params(&child, &[])?;
                            if seen_title {
                                return Err(FormatError::QimlDeserialize(
                                    "Duplicate 'title' in metadata".to_string(),
                                ));
                            }
                            seen_title = true;
                            metadata.title = Some(read_required_leaf_value(&child, "title")?);
                        }
                        "artist" => {
                            reject_unknown_params(&child, &[])?;
                            if seen_artist {
                                return Err(FormatError::QimlDeserialize(
                                    "Duplicate 'artist' in metadata".to_string(),
                                ));
                            }
                            seen_artist = true;
                            metadata.artist = Some(read_required_leaf_value(&child, "artist")?);
                        }
                        "album" => {
                            reject_unknown_params(&child, &[])?;
                            if seen_album {
                                return Err(FormatError::QimlDeserialize(
                                    "Duplicate 'album' in metadata".to_string(),
                                ));
                            }
                            seen_album = true;
                            metadata.album = Some(read_required_leaf_value(&child, "album")?);
                        }
                        "length" => {
                            reject_unknown_params(&child, &[])?;
                            if seen_length {
                                return Err(FormatError::QimlDeserialize(
                                    "Duplicate 'length' in metadata".to_string(),
                                ));
                            }
                            seen_length = true;
                            let txt = read_required_leaf_value(&child, "length")?;
                            metadata.length = Some(parse_timestamp(&txt)?);
                        }
                        "voice" => {
                            reject_unknown_params(&child, &["id", "role", "kind"])?;

                            let id = get_opt_str(&child, "id")?
                                .ok_or_else(|| {
                                    FormatError::QimlDeserialize(
                                        "Voice declaration missing 'id' parameter".to_string(),
                                    )
                                })?
                                .to_string();

                            let role = match child.get("role") {
                                Some(ParamValue::Enum(r)) => match r.as_str() {
                                    "primary" => Some(VoiceRole::Primary),
                                    "secondary" => Some(VoiceRole::Secondary),
                                    "tertiary" => Some(VoiceRole::Tertiary),
                                    other => {
                                        return Err(FormatError::QimlDeserialize(format!(
                                            "Unknown voice role '{other}'"
                                        )));
                                    }
                                },
                                Some(ParamValue::String(_)) => {
                                    return Err(FormatError::QimlDeserialize(
                                        "Voice 'role' must be an unquoted enum (primary, secondary, or tertiary)"
                                            .to_string(),
                                    ));
                                }
                                None => None,
                            };

                            let kind = match child.get("kind") {
                                Some(ParamValue::Enum(k)) => match k.as_str() {
                                    "person" => Some(AgentKind::Person),
                                    "character" => Some(AgentKind::Character),
                                    "group" => Some(AgentKind::Group),
                                    other => {
                                        return Err(FormatError::QimlDeserialize(format!(
                                            "Unknown agent kind '{other}'"
                                        )));
                                    }
                                },
                                Some(ParamValue::String(_)) => {
                                    return Err(FormatError::QimlDeserialize(
                                        "Voice 'kind' must be an unquoted enum (person, character, or group)"
                                            .to_string(),
                                    ));
                                }
                                None => None,
                            };

                            let lower_id = id.trim().to_ascii_lowercase();
                            let is_initial = seen_voice_ids.insert(lower_id);
                            if is_initial && role.is_none() {
                                return Err(FormatError::QimlDeserialize(format!(
                                    "Voice '{id}' missing 'role' parameter on initial declaration"
                                )));
                            }

                            let singer = match &child.body {
                                NodeBody::Empty => {
                                    if !is_initial {
                                        return Err(FormatError::QimlDeserialize(format!(
                                            "Repeated voice node for '{id}' must specify a singer in its body"
                                        )));
                                    }
                                    None
                                }
                                NodeBody::Value { text, footer } => {
                                    if footer.is_some() {
                                        return Err(FormatError::QimlDeserialize(
                                            "Voice node cannot have a footer".to_string(),
                                        ));
                                    }
                                    let trimmed = text.trim();
                                    if trimmed.is_empty() {
                                        return Err(FormatError::QimlDeserialize(
                                            "Voice singer body cannot be empty".to_string(),
                                        ));
                                    }
                                    Some(trimmed.to_string())
                                }
                                NodeBody::Container(_) => {
                                    return Err(FormatError::QimlDeserialize(
                                        "Voice node cannot be a container".to_string(),
                                    ));
                                }
                            };

                            metadata.voices.push(RawVoiceDecl {
                                id,
                                role,
                                kind,
                                singer,
                            });
                        }
                        "source" => {
                            reject_unknown_params(&child, &["kind", "name"])?;
                            let kind = get_opt_str(&child, "kind")?
                                .ok_or_else(|| {
                                    FormatError::QimlDeserialize(
                                        "Source missing 'kind' parameter".to_string(),
                                    )
                                })?
                                .to_string();
                            let name = get_opt_str(&child, "name")?.map(str::to_string);
                            let content = match &child.body {
                                NodeBody::Value { text, footer } => {
                                    if footer.is_some() {
                                        return Err(FormatError::QimlDeserialize(
                                            "Source node cannot have a footer".to_string(),
                                        ));
                                    }
                                    let trimmed = text.trim();
                                    if trimmed.is_empty() {
                                        None
                                    } else {
                                        Some(trimmed.to_string())
                                    }
                                }
                                NodeBody::Empty => None,
                                NodeBody::Container(_) => {
                                    return Err(FormatError::QimlDeserialize(
                                        "Source node cannot be a container".to_string(),
                                    ));
                                }
                            };
                            metadata.sources.push(Source {
                                kind,
                                name,
                                content,
                            });
                        }
                        other => {
                            return Err(FormatError::QimlDeserialize(format!(
                                "Unknown metadata node '{other}'"
                            )));
                        }
                    }
                }
            }
            "lyrics" => {
                if seen_lyrics {
                    return Err(FormatError::QimlDeserialize(
                        "Duplicate 'lyrics' block".to_string(),
                    ));
                }
                seen_lyrics = true;
                reject_unknown_params(&node, &["offset"])?;
                if let Some(offset_str) = get_opt_str(&node, "offset")? {
                    lyrics_offset = Some(SignedTimestamp::parse(offset_str)?);
                }

                let line_nodes = match node.body {
                    NodeBody::Container(line_nodes) => line_nodes,
                    NodeBody::Empty => Vec::new(),
                    NodeBody::Value { .. } => {
                        return Err(FormatError::QimlDeserialize(
                            "'lyrics' cannot have a value body".to_string(),
                        ));
                    }
                };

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

                    reject_unknown_params(&l_node, &["offset", "duration", "voice"])?;

                    let offset = match get_opt_str(&l_node, "offset")? {
                        Some(s) => parse_timestamp(s)?,
                        None => Duration::ZERO,
                    };

                    let dur_str = get_opt_str(&l_node, "duration")?.ok_or_else(|| {
                        FormatError::QimlDeserialize(format!(
                            "Line at {offset:?} missing 'duration' parameter"
                        ))
                    })?;
                    let duration = parse_timestamp(dur_str)?;

                    let voices = match get_opt_str(&l_node, "voice")? {
                        Some(v) => {
                            let list: Vec<String> =
                                v.split_whitespace().map(str::to_string).collect();
                            if list.is_empty() {
                                return Err(FormatError::QimlDeserialize(
                                    "Line 'voice' parameter cannot be empty".to_string(),
                                ));
                            }
                            list
                        }
                        None => Vec::new(),
                    };

                    let (text, footer) = match &l_node.body {
                        NodeBody::Value { text, footer } => (text.as_str(), footer.as_deref()),
                        NodeBody::Empty => {
                            return Err(FormatError::QimlDeserialize(
                                "Lyric line cannot be empty".to_string(),
                            ));
                        }
                        NodeBody::Container(_) => {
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
                        voices,
                        segments,
                    });
                }
            }
            other => {
                return Err(FormatError::QimlDeserialize(format!(
                    "Unknown top-level node '{other}', expected 'metadata' or 'lyrics'"
                )));
            }
        }
    }

    let raw = RawMlyr {
        metadata,
        lyrics_offset,
        lines: raw_lines,
    };

    normalize_raw_mlyr(raw)
}

fn get_opt_str<'a>(node: &'a Node, key: &str) -> Result<Option<&'a str>, FormatError> {
    match node.get(key) {
        Some(ParamValue::String(s)) => Ok(Some(s.as_str())),
        Some(ParamValue::Enum(e)) => Err(FormatError::QimlDeserialize(format!(
            "Parameter '{key}' on '{}' must be a quoted string, found unquoted enum '{e}'",
            node.name
        ))),
        None => Ok(None),
    }
}

fn reject_unknown_params(node: &Node, allowed: &[&str]) -> Result<(), FormatError> {
    for param in &node.params {
        if !allowed.contains(&param.key.as_str()) {
            return Err(FormatError::QimlDeserialize(format!(
                "Unknown parameter '{}' on '{}'",
                param.key, node.name
            )));
        }
    }
    Ok(())
}

fn read_required_leaf_value(node: &Node, field: &str) -> Result<String, FormatError> {
    match &node.body {
        NodeBody::Value { text, footer } => {
            if footer.is_some() {
                return Err(FormatError::QimlDeserialize(format!(
                    "'{field}' cannot have a footer"
                )));
            }
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Err(FormatError::QimlDeserialize(format!(
                    "'{field}' cannot be empty"
                )));
            }
            Ok(trimmed.to_string())
        }
        NodeBody::Empty => Err(FormatError::QimlDeserialize(format!(
            "'{field}' cannot be empty"
        ))),
        NodeBody::Container(_) => Err(FormatError::QimlDeserialize(format!(
            "'{field}' cannot be a container"
        ))),
    }
}
