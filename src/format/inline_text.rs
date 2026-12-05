use std::time::Duration;

use super::FormatError;
use super::timestamp::{format_short_duration, parse_timestamp};
use crate::model::Segment;

/// Parses inline text with `~` sync markers and relative durations in `@ footer`
pub fn parse_qiml_inline_text(
    text: &str,
    footer: Option<&str>,
) -> Result<Vec<Segment>, FormatError> {
    let timestamps = match footer {
        Some(f) if !f.trim().is_empty() => {
            let mut list = Vec::new();
            for part in f.split_whitespace() {
                list.push(parse_timestamp(part)?);
            }
            list
        }
        _ => Vec::new(),
    };

    if text.trim().is_empty() {
        return Err(FormatError::InvalidInlineText {
            reason: "lyric line text cannot be empty".to_string(),
        });
    }

    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();

    let starts_with_tilde = if let Some(&'~') = chars.peek() {
        chars.next();
        true
    } else {
        false
    };

    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next_c) = chars.next() {
                    match next_c {
                        '\\' => current.push('\\'),
                        '~' => current.push('~'),
                        other => {
                            current.push('\\');
                            current.push(other);
                        }
                    }
                } else {
                    current.push('\\');
                }
            }
            '~' => {
                tokens.push(std::mem::take(&mut current));
            }
            other => current.push(other),
        }
    }
    tokens.push(current);

    let expected_timestamps = if starts_with_tilde {
        tokens.len()
    } else {
        tokens.len().saturating_sub(1)
    };

    if timestamps.len() != expected_timestamps {
        return Err(FormatError::InvalidInlineText {
            reason: format!(
                "Mismatched sync counts: text has {} sync marker(s) but footer has {} timestamp(s)",
                expected_timestamps,
                timestamps.len()
            ),
        });
    }

    let mut segments = Vec::with_capacity(tokens.len());
    if starts_with_tilde {
        for (token, ts) in tokens.into_iter().zip(timestamps) {
            segments.push(Segment {
                offset: ts,
                text: token,
            });
        }
    } else {
        let mut iter = tokens.into_iter();
        if let Some(first_text) = iter.next() {
            segments.push(Segment {
                offset: Duration::ZERO,
                text: first_text,
            });
            for (token, ts) in iter.zip(timestamps) {
                segments.push(Segment {
                    offset: ts,
                    text: token,
                });
            }
        }
    }

    if segments.is_empty() || segments.iter().all(|s| s.text.trim().is_empty()) {
        return Err(FormatError::InvalidInlineText {
            reason: "lyric line text cannot be empty".to_string(),
        });
    }

    Ok(segments)
}

/// Formats segments into QIML inline text (with `~` markers) and optional footer timestamps
pub fn format_qiml_inline_text(segments: &[Segment]) -> (String, Option<String>) {
    if segments.is_empty() {
        return (String::new(), None);
    }

    if segments.len() == 1 && segments[0].offset.is_zero() {
        return (escape_inline_text(&segments[0].text), None);
    }

    let mut text_out = String::new();
    let mut footer_parts = Vec::new();

    if segments[0].offset.is_zero() {
        text_out.push_str(&escape_inline_text(&segments[0].text));
        for seg in &segments[1..] {
            text_out.push('~');
            text_out.push_str(&escape_inline_text(&seg.text));
            footer_parts.push(format_short_duration(seg.offset));
        }
    } else {
        for seg in segments {
            text_out.push('~');
            text_out.push_str(&escape_inline_text(&seg.text));
            footer_parts.push(format_short_duration(seg.offset));
        }
    }

    let footer = if footer_parts.is_empty() {
        None
    } else {
        Some(footer_parts.join(" "))
    };

    (text_out, footer)
}

fn escape_inline_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '~' => out.push_str("\\~"),
            _ => out.push(c),
        }
    }
    out
}
