use std::collections::HashMap;
use std::time::Duration;

use crate::ConversionError;
use crate::model::{LineKind, Mlyr, VoiceRole};

use super::timestamp::format_lrc_timestamp;

pub(super) fn serialize_lrc(mlyr: &Mlyr) -> Result<String, ConversionError> {
    mlyr.validate()?;
    let mut output = String::new();

    let meta = mlyr.metadata();
    if let Some(ti) = meta.and_then(|m| m.title.as_deref()) {
        output.push_str(&format!("[ti:{ti}]\n"));
    }
    if let Some(ar) = meta.and_then(|m| m.artist.as_deref()) {
        output.push_str(&format!("[ar:{ar}]\n"));
    }
    if let Some(al) = meta.and_then(|m| m.album.as_deref()) {
        output.push_str(&format!("[al:{al}]\n"));
    }
    if let Some(len) = meta.and_then(|m| m.length) {
        output.push_str(&format!("[length:{}]\n", format_lrc_timestamp(len)));
    }
    if let Some(m) = meta {
        for src in &m.sources {
            if matches!(src.kind.as_str(), "au" | "lr" | "by" | "re" | "ve" | "tool") {
                if let Some(val) = src.name.as_deref().or(src.content.as_deref()) {
                    output.push_str(&format!("[{}:{val}]\n", src.kind));
                }
            }
        }
    }

    let voice_map: HashMap<&str, &'static str> = meta
        .map(|m| {
            m.voices
                .iter()
                .map(|v| {
                    let tag = match v.role {
                        VoiceRole::Primary => "v1",
                        VoiceRole::Secondary => "v2",
                        VoiceRole::Tertiary => "v3",
                    };
                    (v.id.as_str(), tag)
                })
                .collect()
        })
        .unwrap_or_default();
    let emit_voices = !voice_map.is_empty();

    let lines = mlyr.lines();
    let mut emitted: Vec<(Duration, bool, String)> = Vec::with_capacity(lines.len() * 2);

    for (idx, line) in lines.iter().enumerate() {
        let mut row = format!("[{}]", format_lrc_timestamp(line.offset));

        let mut body = String::new();
        if emit_voices {
            if line.voices.len() > 1 {
                body.push_str("v1000:");
            } else if let Some(v) = line.voices.first() {
                let tag = voice_map.get(v.as_str()).copied().unwrap_or("v1");
                body.push_str(tag);
                body.push(':');
            }
        }

        let has_word_sync =
            line.segments.len() > 1 || line.segments.iter().any(|s| s.offset != Duration::ZERO);

        if has_word_sync {
            for seg in &line.segments {
                let abs_ts = line.offset + seg.offset;
                body.push_str(&format!("<{}>{}", format_lrc_timestamp(abs_ts), seg.text));
            }
            let last_abs_ts = line
                .segments
                .last()
                .map(|s| line.offset + s.offset)
                .unwrap_or(line.offset);
            if line.end() > last_abs_ts || line.segments.last().is_some_and(|s| !s.text.is_empty())
            {
                body.push_str(&format!("<{}>", format_lrc_timestamp(line.end())));
            }
        } else {
            for seg in &line.segments {
                body.push_str(&seg.text);
            }
        }

        if line.is_bg() {
            row.push_str(&format!("[bg:{body}]"));
        } else {
            row.push_str(&body);
        }
        row.push('\n');
        emitted.push((line.offset, false, row));

        if !has_word_sync {
            let next_same_kind_offset = lines[idx + 1..]
                .iter()
                .find(|other| other.kind == line.kind)
                .map(|other| other.offset);

            if next_same_kind_offset.is_none_or(|next| line.end() < next) {
                let end_ts = format_lrc_timestamp(line.end());
                let closer = match line.kind {
                    LineKind::Main => format!("[{end_ts}]\n"),
                    LineKind::Background => format!("[{end_ts}][bg:]\n"),
                };
                emitted.push((line.end(), true, closer));
            }
        }
    }

    emitted.sort_by_key(|(ts, is_closer, _)| (*ts, !*is_closer));
    for (_, _, row) in emitted {
        output.push_str(&row);
    }

    Ok(output)
}
