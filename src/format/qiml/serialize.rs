use crate::format::FormatError;
use crate::format::inline_text::format_qiml_inline_text;
use crate::format::timestamp::{format_position, format_short_duration};
use crate::model::{AgentKind, LineKind, Mlyr, VoiceRole};
use qiml::model::{Document, Node, NodeBody};
use qiml::writer::Writer;

pub(crate) fn serialize_qiml(mlyr: &Mlyr, compact: bool) -> Result<String, FormatError> {
    mlyr.validate()?;

    let mut doc = Document::with_header("mlyr");

    if !mlyr.metadata().map_or(true, |m| m.is_empty()) {
        let meta = mlyr.metadata_ref();
        let mut meta_children = Vec::new();

        if let Some(ref title) = meta.title {
            meta_children.push(Node::value("title", title));
        }
        if let Some(ref artist) = meta.artist {
            meta_children.push(Node::value("artist", artist));
        }
        if let Some(ref album) = meta.album {
            meta_children.push(Node::value("album", album));
        }
        if let Some(length) = meta.length {
            meta_children.push(Node::value("length", format_position(length)));
        }

        for voice in &meta.voices {
            let role_str = match voice.role {
                VoiceRole::Primary => "primary",
                VoiceRole::Secondary => "secondary",
                VoiceRole::Tertiary => "tertiary",
            };

            if voice.singers.is_empty() {
                meta_children.push(
                    Node::leaf("voice")
                        .with_key_value("id", voice.id.as_str())
                        .with_enum("role", role_str)
                        .with_enum("kind", agent_kind_str(voice.kind)),
                );
            } else if voice.singers[0].kind != voice.kind {
                meta_children.push(
                    Node::leaf("voice")
                        .with_key_value("id", voice.id.as_str())
                        .with_enum("role", role_str)
                        .with_enum("kind", agent_kind_str(voice.kind)),
                );
                for singer in &voice.singers {
                    let mut v_node =
                        Node::value("voice", &singer.name).with_key_value("id", voice.id.as_str());
                    if singer.kind != voice.kind {
                        v_node = v_node.with_enum("kind", agent_kind_str(singer.kind));
                    }
                    meta_children.push(v_node);
                }
            } else {
                for (idx, singer) in voice.singers.iter().enumerate() {
                    let mut v_node =
                        Node::value("voice", &singer.name).with_key_value("id", voice.id.as_str());
                    if idx == 0 {
                        v_node = v_node
                            .with_enum("role", role_str)
                            .with_enum("kind", agent_kind_str(voice.kind));
                    } else if singer.kind != voice.kind {
                        v_node = v_node.with_enum("kind", agent_kind_str(singer.kind));
                    }
                    meta_children.push(v_node);
                }
            }
        }

        for src in &meta.sources {
            let mut node = Node::leaf("source").with_key_value("kind", &src.kind);
            if let Some(ref name) = src.name {
                node = node.with_key_value("name", name);
            }
            if let Some(ref content) = src.content {
                node.body = NodeBody::Value {
                    text: content.clone(),
                    footer: None,
                };
            }
            meta_children.push(node);
        }

        doc.nodes.push(Node::container("metadata", meta_children));
    }

    if !mlyr.lyrics().lines.is_empty() {
        let mut line_nodes = Vec::with_capacity(mlyr.lyrics().lines.len());
        let omit_default_voice = mlyr.metadata_ref().voices.is_empty();

        for line in mlyr.lines() {
            let name = match line.kind {
                LineKind::Main => "line",
                LineKind::Background => "bg",
            };
            let mut l_node = Node::leaf(name);

            if !line.offset.is_zero() {
                l_node = l_node.with_key_value("offset", format_short_duration(line.offset));
            }

            l_node = l_node.with_key_value("duration", format_short_duration(line.duration));

            if !(omit_default_voice && line.voices.len() == 1 && line.voices[0].is_default()) {
                let joined: Vec<&str> = line.voices.iter().map(|v| v.as_str()).collect();
                l_node = l_node.with_key_value("voice", joined.join(" "));
            }

            let (text, footer) = format_qiml_inline_text(&line.segments);
            l_node.body = NodeBody::Value { text, footer };

            line_nodes.push(l_node);
        }

        doc.nodes.push(Node::container("lyrics", line_nodes));
    }

    let mut w = Writer::new(Vec::new());
    if compact {
        w.set_indent(' ', 0);
    } else {
        w.set_indent('\t', 1);
    }
    w.write_document(&doc)
        .map_err(|e| FormatError::QimlSerialize(e.to_string()))?;

    String::from_utf8(w.into_inner()).map_err(|e| FormatError::QimlSerialize(e.to_string()))
}

fn agent_kind_str(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Person => "person",
        AgentKind::Character => "character",
        AgentKind::Group => "group",
    }
}
