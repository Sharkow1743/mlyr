use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::ConversionError;
use crate::builders::MlyrBuilder;
use crate::format::SignedTimestamp;
use crate::model::{AgentKind, Line, LineKind, Mlyr, Segment, Source, Voice, VoiceId, VoiceRole};

use super::inline::{
    contains_inline_word_timestamp, extract_inline_bg_blocks, extract_voice_prefix,
    is_wrapped_in_parens, parse_inline_segments, strip_bg_marker, strip_standalone_bg_bracket,
};
use super::timestamp::{parse_lrc_length, parse_lrc_timestamp};

const MIN_LINE_DURATION: Duration = Duration::from_millis(1);
const DEFAULT_TAIL_DURATION: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
struct ParsedLrcEntry {
    kind: LineKind,
    offset: Duration,
    explicit_end: Option<Duration>,
    voices: Vec<String>,
    segments: Vec<Segment>,
    parenthesized_bg_candidate: bool,
}

#[derive(Default)]
struct ParsedLrcMetadata {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    length: Option<Duration>,
    sources: Vec<Source>,
}

pub(super) fn parse_lrc(input: &str) -> Result<Mlyr, ConversionError> {
    let content = input.strip_prefix('\u{FEFF}').unwrap_or(input);

    let mut parsed_entries: Vec<ParsedLrcEntry> = Vec::new();
    let mut metadata = ParsedLrcMetadata::default();
    let mut lyrics_offset: Option<SignedTimestamp> = None;

    for raw_line in content.lines() {
        let raw_line = raw_line.trim();
        if raw_line.is_empty() || raw_line.starts_with('#') || raw_line.starts_with("//") {
            continue;
        }

        if is_metadata_tag_line(raw_line) {
            apply_metadata_tag(raw_line, &mut metadata, &mut lyrics_offset);
            continue;
        }

        if let Some(bg_inner) = strip_standalone_bg_bracket(raw_line) {
            let (bg_voices, bg_body) = extract_voice_prefix(bg_inner);
            let (segments, first_ts, explicit_end) = parse_inline_segments(bg_body, None);
            let offset = first_ts.ok_or_else(|| ConversionError::InvalidFormat {
                format_name: "Lrc",
                message: format!("Background tag lacks timestamp: '{raw_line}'"),
            })?;
            if is_empty_segments(&segments) {
                close_previous_entry(&mut parsed_entries, Some(LineKind::Background), offset);
            } else {
                parsed_entries.push(ParsedLrcEntry {
                    kind: LineKind::Background,
                    offset,
                    explicit_end,
                    voices: bg_voices,
                    segments,
                    parenthesized_bg_candidate: false,
                });
            }
            continue;
        }

        let (timestamps, remainder) = split_leading_timestamps(raw_line);
        if timestamps.is_empty() {
            return Err(ConversionError::InvalidFormat {
                format_name: "Lrc",
                message: format!("Unsynced LRC line is not allowed: '{raw_line}'"),
            });
        }

        if remainder.is_empty() {
            close_previous_entry(&mut parsed_entries, None, timestamps[0]);
            continue;
        }

        let (line_timestamps, body_after_line_ts) =
            if timestamps.len() > 1 && contains_inline_word_timestamp(remainder) {
                let first_bracket_end = raw_line.find(']').unwrap() + 1;
                (vec![timestamps[0]], raw_line[first_bracket_end..].trim())
            } else {
                (timestamps, remainder)
            };

        let (main_body, inline_bgs) = if line_timestamps.len() == 1 {
            extract_inline_bg_blocks(body_after_line_ts)
        } else {
            (body_after_line_ts.to_string(), Vec::new())
        };

        let (voices, main_body_no_voice) = extract_voice_prefix(main_body.trim());
        let main_trimmed = main_body_no_voice.trim();

        if main_trimmed.is_empty() {
            if inline_bgs.is_empty() {
                close_previous_entry(
                    &mut parsed_entries,
                    Some(LineKind::Main),
                    line_timestamps[0],
                );
            }
        } else if let Some(bg_inner) = strip_bg_marker(main_trimmed) {
            let (bg_voices, bg_body) = extract_voice_prefix(bg_inner);
            let eff_voices = if bg_voices.is_empty() {
                voices.clone()
            } else {
                bg_voices
            };
            for &ts in &line_timestamps {
                let (segments, first_ts, explicit_end) = parse_inline_segments(bg_body, Some(ts));
                let offset = first_ts.unwrap_or(ts);
                if is_empty_segments(&segments) {
                    close_previous_entry(&mut parsed_entries, Some(LineKind::Background), offset);
                } else {
                    parsed_entries.push(ParsedLrcEntry {
                        kind: LineKind::Background,
                        offset,
                        explicit_end,
                        voices: eff_voices.clone(),
                        segments,
                        parenthesized_bg_candidate: false,
                    });
                }
            }
        } else {
            for &ts in &line_timestamps {
                let (segments, _, explicit_end) = parse_inline_segments(main_trimmed, Some(ts));
                if is_empty_segments(&segments) {
                    close_previous_entry(&mut parsed_entries, Some(LineKind::Main), ts);
                    continue;
                }
                let full_text: String = segments.iter().map(|s| s.text.as_str()).collect();
                parsed_entries.push(ParsedLrcEntry {
                    kind: LineKind::Main,
                    offset: ts,
                    explicit_end,
                    voices: voices.clone(),
                    segments,
                    parenthesized_bg_candidate: is_wrapped_in_parens(full_text.trim()),
                });
            }
        }

        let parent_ts = line_timestamps[0];
        for bg_inner in inline_bgs {
            let (bg_voices, bg_body) = extract_voice_prefix(&bg_inner);
            let eff_voices = if bg_voices.is_empty() {
                voices.clone()
            } else {
                bg_voices
            };
            let (segments, first_ts, explicit_end) =
                parse_inline_segments(bg_body, Some(parent_ts));
            let offset = first_ts.unwrap_or(parent_ts);
            if is_empty_segments(&segments) {
                close_previous_entry(&mut parsed_entries, Some(LineKind::Background), offset);
            } else {
                parsed_entries.push(ParsedLrcEntry {
                    kind: LineKind::Background,
                    offset,
                    explicit_end,
                    voices: eff_voices,
                    segments,
                    parenthesized_bg_candidate: false,
                });
            }
        }
    }

    if let Some(shift) = lyrics_offset {
        if !parsed_entries.is_empty() && !shift.magnitude.is_zero() {
            if shift.negative {
                let min_offset = parsed_entries
                    .iter()
                    .map(|e| e.offset)
                    .min()
                    .unwrap_or(Duration::ZERO);
                let effective = shift.magnitude.min(min_offset);
                for entry in &mut parsed_entries {
                    entry.offset -= effective;
                    if let Some(ref mut end) = entry.explicit_end {
                        *end = end.saturating_sub(effective);
                    }
                }
            } else {
                for entry in &mut parsed_entries {
                    entry.offset = entry.offset.saturating_add(shift.magnitude);
                    if let Some(ref mut end) = entry.explicit_end {
                        *end = end.saturating_add(shift.magnitude);
                    }
                }
            }
        }
    }

    promote_parenthesized_backgrounds(&mut parsed_entries);
    parsed_entries.sort_by_key(|e| (e.offset, e.kind == LineKind::Background));

    let voice_decls = resolve_lrc_voices(&mut parsed_entries);
    let lines = finalize_durations(&parsed_entries, metadata.length)?;

    if let Some(shift) = lyrics_offset {
        if !shift.negative && !shift.magnitude.is_zero() {
            if let Some(ref mut track_len) = metadata.length {
                let max_end = lines
                    .iter()
                    .map(|l| l.end())
                    .max()
                    .unwrap_or(Duration::ZERO);
                *track_len = (*track_len).max(max_end);
            }
        }
    }

    let mut builder = MlyrBuilder::new();
    if let Some(ti) = metadata.title {
        builder = builder.title(ti);
    }
    if let Some(ar) = metadata.artist {
        builder = builder.artist(ar);
    }
    if let Some(al) = metadata.album {
        builder = builder.album(al);
    }
    builder = builder
        .length_opt(metadata.length)
        .add_sources(metadata.sources);

    for (vid, role, kind) in voice_decls {
        builder = builder.add_voice(Voice::with_kind(VoiceId::new(vid)?, role, kind));
    }

    builder = builder.add_lines(lines);
    Ok(builder.build()?)
}

fn is_empty_segments(segments: &[Segment]) -> bool {
    segments.is_empty() || segments.iter().all(|s| s.text.trim().is_empty())
}

fn close_previous_entry(
    entries: &mut [ParsedLrcEntry],
    kind_filter: Option<LineKind>,
    ts: Duration,
) {
    let target = match kind_filter {
        Some(k) => entries
            .iter_mut()
            .rfind(|e| e.kind == k && e.explicit_end.is_none() && ts > e.offset),
        None => entries
            .iter_mut()
            .rfind(|e| e.explicit_end.is_none() && ts > e.offset),
    };
    if let Some(prev) = target {
        prev.explicit_end = Some(ts);
    }
}

fn resolve_lrc_voices(entries: &mut [ParsedLrcEntry]) -> Vec<(String, VoiceRole, AgentKind)> {
    let mut non_group_ids: Vec<String> = Vec::new();
    let mut has_v1000 = false;

    for entry in entries.iter() {
        for vid in &entry.voices {
            if vid == "v1000" {
                has_v1000 = true;
            } else if !non_group_ids.contains(vid) {
                non_group_ids.push(vid.clone());
            }
        }
    }

    non_group_ids.sort_by_key(|id| {
        id.strip_prefix('v')
            .or_else(|| id.strip_prefix('V'))
            .and_then(|d| d.parse::<u64>().ok())
            .unwrap_or(u64::MAX)
    });

    if non_group_ids.len() > 3 {
        let kept: Vec<String> = non_group_ids[..3].to_vec();
        let fallback = kept[2].clone();
        for entry in entries.iter_mut() {
            let mut next = Vec::with_capacity(entry.voices.len());
            for v in &entry.voices {
                let mapped = if v == "v1000" || kept.contains(v) {
                    v.clone()
                } else {
                    fallback.clone()
                };
                if !next.contains(&mapped) {
                    next.push(mapped);
                }
            }
            entry.voices = next;
        }
        non_group_ids = kept;
    }

    // If `v1000` is used alongside solo voices, expand `v1000` into a multi-voice group line
    // (keeping total declared voices <= 3).
    let expand_v1000 = has_v1000 && !non_group_ids.is_empty();
    if expand_v1000 {
        let group_target: Vec<String> = non_group_ids.iter().take(3).cloned().collect();
        for entry in entries.iter_mut() {
            if entry.voices.iter().any(|v| v == "v1000") {
                let mut next = Vec::new();
                for v in &entry.voices {
                    if v == "v1000" {
                        for gv in &group_target {
                            if !next.contains(gv) {
                                next.push(gv.clone());
                            }
                        }
                    } else if !next.contains(v) {
                        next.push(v.clone());
                    }
                }
                entry.voices = next;
            }
        }
    } else if has_v1000 {
        non_group_ids.push("v1000".to_string());
    }

    if non_group_ids.is_empty() {
        return Vec::new();
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for vid in non_group_ids {
        if !seen.insert(vid.clone()) {
            continue;
        }
        let role = match out.len() {
            0 => VoiceRole::Primary,
            1 => VoiceRole::Secondary,
            _ => VoiceRole::Tertiary,
        };
        let kind = if vid == "v1000" {
            AgentKind::Group
        } else {
            AgentKind::Person
        };
        out.push((vid, role, kind));
    }
    out
}

fn is_metadata_tag_line(line: &str) -> bool {
    if !(line.starts_with('[') && line.ends_with(']')) {
        return false;
    }
    let inner = &line[1..line.len() - 1];
    if inner.contains(']') || parse_lrc_timestamp(inner).is_some() {
        return false;
    }
    let Some((key, _)) = inner.split_once(':') else {
        return false;
    };
    let key = key.trim();
    !key.is_empty()
        && !key.eq_ignore_ascii_case("bg")
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn apply_metadata_tag(
    raw_line: &str,
    metadata: &mut ParsedLrcMetadata,
    lyrics_offset: &mut Option<SignedTimestamp>,
) {
    let tag_content = &raw_line[1..raw_line.len() - 1];
    let Some((raw_key, raw_val)) = tag_content.split_once(':') else {
        return;
    };
    let key = raw_key.trim().to_lowercase();
    let val = raw_val.trim().to_string();
    if val.is_empty() {
        return;
    }
    match key.as_str() {
        "ti" => metadata.title = Some(val),
        "ar" => metadata.artist = Some(val),
        "al" => metadata.album = Some(val),
        "length" => {
            if let Some(dur) = parse_lrc_length(&val) {
                if !dur.is_zero() {
                    metadata.length = Some(dur);
                }
            }
        }
        "offset" => {
            if let Ok(ms) = val.parse::<i64>() {
                *lyrics_offset = Some(SignedTimestamp {
                    negative: ms < 0,
                    magnitude: Duration::from_millis(ms.unsigned_abs()),
                });
            }
        }
        "au" | "lr" | "by" | "re" | "ve" | "tool" => {
            metadata.sources.push(Source::with_name(key, val));
        }
        _ => {}
    }
}

fn split_leading_timestamps(raw_line: &str) -> (Vec<Duration>, &str) {
    let mut idx = 0;
    let mut timestamps = Vec::new();
    loop {
        let rest = raw_line[idx..].trim_start_matches([' ', '\t']);
        let skipped = raw_line.len() - idx - rest.len();
        if rest.starts_with('[') {
            if let Some(close_idx) = rest.find(']') {
                let ts_str = &rest[1..close_idx];
                if let Some(duration) = parse_lrc_timestamp(ts_str) {
                    timestamps.push(duration);
                    idx += skipped + close_idx + 1;
                    continue;
                }
            }
        }
        break;
    }
    (timestamps, raw_line[idx..].trim())
}

fn promote_parenthesized_backgrounds(entries: &mut [ParsedLrcEntry]) {
    let mut prev_bg_end: Option<Duration> = None;
    for entry in entries.iter_mut() {
        if entry.kind == LineKind::Background {
            prev_bg_end = entry
                .explicit_end
                .or(Some(entry.offset + MIN_LINE_DURATION));
            continue;
        }
        if entry.parenthesized_bg_candidate
            && prev_bg_end.is_none_or(|prev_end| entry.offset >= prev_end)
        {
            entry.kind = LineKind::Background;
            prev_bg_end = entry
                .explicit_end
                .or(Some(entry.offset + MIN_LINE_DURATION));
        }
    }
}

fn finalize_durations(
    entries: &[ParsedLrcEntry],
    track_length: Option<Duration>,
) -> Result<Vec<Line>, ConversionError> {
    let mut main_indices = Vec::new();
    let mut bg_indices = Vec::new();
    for (idx, entry) in entries.iter().enumerate() {
        match entry.kind {
            LineKind::Main => main_indices.push(idx),
            LineKind::Background => bg_indices.push(idx),
        }
    }

    let main_pos: HashMap<usize, usize> = main_indices
        .iter()
        .enumerate()
        .map(|(pos, &idx)| (idx, pos))
        .collect();
    let bg_pos: HashMap<usize, usize> = bg_indices
        .iter()
        .enumerate()
        .map(|(pos, &idx)| (idx, pos))
        .collect();

    let mut lines = Vec::with_capacity(entries.len());
    for (idx, entry) in entries.iter().enumerate() {
        let last_seg_offset = entry
            .segments
            .last()
            .map(|s| s.offset)
            .unwrap_or(Duration::ZERO);

        let next_same_kind_offset = match entry.kind {
            LineKind::Main => main_pos
                .get(&idx)
                .and_then(|&p| main_indices.get(p + 1))
                .map(|&next_i| entries[next_i].offset),
            LineKind::Background => bg_pos
                .get(&idx)
                .and_then(|&p| bg_indices.get(p + 1))
                .map(|&next_i| entries[next_i].offset),
        };

        let duration = if let Some(end) = entry.explicit_end {
            end.saturating_sub(entry.offset)
                .max(MIN_LINE_DURATION)
                .max(last_seg_offset)
        } else if let Some(next_offset) = next_same_kind_offset {
            let delta = next_offset.saturating_sub(entry.offset);
            if delta.is_zero() {
                MIN_LINE_DURATION.max(last_seg_offset)
            } else {
                delta.max(last_seg_offset)
            }
        } else {
            match track_length {
                Some(len) if len > entry.offset => (len - entry.offset)
                    .min(DEFAULT_TAIL_DURATION)
                    .max(MIN_LINE_DURATION)
                    .max(last_seg_offset),
                _ => DEFAULT_TAIL_DURATION.max(last_seg_offset),
            }
        };

        let voices = if entry.voices.is_empty() {
            vec![VoiceId::default_id()]
        } else {
            let mut list = Vec::with_capacity(entry.voices.len());
            for v in &entry.voices {
                let vid = VoiceId::new(v.as_str())?;
                if !list.contains(&vid) {
                    list.push(vid);
                }
            }
            list
        };

        lines.push(Line {
            kind: entry.kind,
            offset: entry.offset,
            duration,
            voices,
            segments: entry.segments.clone(),
        });
    }
    Ok(lines)
}
