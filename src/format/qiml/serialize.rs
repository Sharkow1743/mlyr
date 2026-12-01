use crate::format::FormatError;
use crate::format::inline_text::format_qiml_inline_text;
use crate::format::timestamp::{format_position, format_short_duration};
use crate::model::{LineKind, Mlyr, VoiceRole};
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

        if !meta.voices.is_empty() {
            let mut v_children = Vec::new();
            for voice in &meta.voices {
                let role_name = match voice.role {
                    VoiceRole::Primary => "primary",
                    VoiceRole::Secondary => "secondary",
                    VoiceRole::Tertiary => "tertiary",
                    VoiceRole::Group => "group",
                };

                if voice.singers.is_empty() {
                    v_children.push(Node::leaf(role_name).with_key_value("id", voice.id.as_str()));
                } else {
                    for singer in &voice.singers {
                        v_children.push(
                            Node::value(role_name, singer).with_key_value("id", voice.id.as_str()),
                        );
                    }
                }
            }
            meta_children.push(Node::container("voices", v_children));
        }

        for src in &meta.sources {
            let mut node = Node::leaf("source").with_key_value("type", &src.kind);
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

            if !(omit_default_voice && line.voice.is_default()) {
                l_node = l_node.with_key_value("voice", line.voice.as_str());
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
