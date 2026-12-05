use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::ConversionError;
use crate::format::normalize::{RawLine, RawMetadata, RawMlyr, RawVoiceDecl, normalize_raw_mlyr};
use crate::model::{AgentKind, LineKind, Mlyr, Segment, Source, VoiceRole};

use super::time::{parse_ttml_time, resolve_end_or_dur};
use super::xml_dom::{XmlElement, XmlNode, as_element, parse_xml_root};

const MIN_LINE_DURATION: Duration = Duration::from_millis(1);
const DEFAULT_TAIL_DURATION: Duration = Duration::from_secs(5);

struct ParsedTtmlAgent {
    id: String,
    kind: AgentKind,
    names: Vec<String>,
    actor: Option<String>,
}

struct ParsedP {
    begin: Option<Duration>,
    end: Option<Duration>,
    voices: Vec<String>,
    main_segments: Vec<(Option<Duration>, Option<Duration>, String)>,
    bg_items: Vec<ParsedBg>,
}

struct ParsedBg {
    begin: Option<Duration>,
    end: Option<Duration>,
    voices: Vec<String>,
    segments: Vec<(Option<Duration>, Option<Duration>, String)>,
}

pub(super) fn parse_ttml(input: &str) -> Result<Mlyr, ConversionError> {
    let root = parse_xml_root(input)?;
    if root.local_name() != "tt" {
        return Err(ConversionError::InvalidFormat {
            format_name: "Ttml",
            message: format!("Expected <tt> root element, found <{}>", root.name),
        });
    }

    let mut metadata = RawMetadata::default();
    let mut artists: Vec<String> = Vec::new();
    let mut songwriters: Vec<String> = Vec::new();
    let mut declared_agents: Vec<ParsedTtmlAgent> = Vec::new();
    let mut agent_idx_by_id: HashMap<String, usize> = HashMap::new();

    for head in root.children.iter().filter_map(as_element) {
        if head.local_name() == "head" {
            for child in head.children.iter().filter_map(as_element) {
                match child.local_name() {
                    "agent" => {
                        register_ttml_agent(child, &mut declared_agents, &mut agent_idx_by_id)
                    }
                    "metadata" => parse_ttml_metadata(
                        child,
                        &mut metadata,
                        &mut artists,
                        &mut songwriters,
                        &mut declared_agents,
                        &mut agent_idx_by_id,
                    ),
                    _ => {}
                }
            }
        }
    }

    if metadata.artist.is_none() && !artists.is_empty() {
        let joined = artists.join(", ");
        if !joined.trim().is_empty() {
            metadata.artist = Some(joined);
        }
    }
    if !songwriters.is_empty() {
        let src = Source::with_name("songwriter", songwriters.join(", "));
        if !metadata.sources.contains(&src) {
            metadata.sources.push(src);
        }
    }

    let body = root
        .children
        .iter()
        .filter_map(as_element)
        .find(|el| el.local_name() == "body")
        .ok_or_else(|| ConversionError::InvalidFormat {
            format_name: "Ttml",
            message: "Missing <body> element in TTML document".to_string(),
        })?;

    if let Some(dur_str) = body.attr("dur") {
        if let Some(dur) = parse_ttml_time(dur_str)? {
            if !dur.is_zero() {
                metadata.length = Some(dur);
            }
        }
    }

    let mut parsed_ps: Vec<(ParsedP, Option<Duration>)> = Vec::new();
    collect_body_paragraphs(body, None, None, &mut parsed_ps)?;

    let mut raw_main: Vec<(Duration, Option<Duration>, Vec<String>, Vec<Segment>)> = Vec::new();
    let mut raw_bg: Vec<(Duration, Option<Duration>, Vec<String>, Vec<Segment>)> = Vec::new();

    for (p, div_end) in parsed_ps {
        if !p.main_segments.is_empty() {
            let first_span_begin = p.main_segments.iter().find_map(|(b, _, _)| *b);
            let last_span_end = p.main_segments.iter().rev().find_map(|(_, e, _)| *e);
            let line_begin = p.begin.or(first_span_begin).unwrap_or(Duration::ZERO);

            if is_empty_raw_segments(&p.main_segments) {
                if let Some(ts) = p.begin.or(first_span_begin) {
                    close_prev_track_line(&mut raw_main, ts);
                }
            } else {
                let line_end = if !p.bg_items.is_empty() {
                    last_span_end.or(p.end).or(div_end)
                } else {
                    match (p.end, last_span_end) {
                        (Some(pe), Some(se)) => Some(pe.max(se)),
                        (Some(pe), None) => Some(pe),
                        (None, Some(se)) => Some(se),
                        (None, None) => div_end,
                    }
                };
                let segments = build_segments(line_begin, p.main_segments);
                raw_main.push((line_begin, line_end, p.voices.clone(), segments));
            }
        } else if p.bg_items.is_empty() {
            if let Some(ts) = p.begin {
                close_prev_track_line(&mut raw_main, ts);
            }
        }

        for bg in p.bg_items {
            if bg.segments.is_empty() {
                if let Some(ts) = bg.begin {
                    close_prev_track_line(&mut raw_bg, ts);
                }
                continue;
            }
            let first_span_begin = bg.segments.iter().find_map(|(b, _, _)| *b);
            let last_span_end = bg.segments.iter().rev().find_map(|(_, e, _)| *e);
            let bg_begin = bg
                .begin
                .or(first_span_begin)
                .or(p.begin)
                .unwrap_or(Duration::ZERO);

            if is_empty_raw_segments(&bg.segments) {
                if let Some(ts) = bg.begin.or(first_span_begin) {
                    close_prev_track_line(&mut raw_bg, ts);
                }
                continue;
            }

            let bg_end = bg.end.or(last_span_end).or(p.end).or(div_end);
            let segments = build_segments(bg_begin, bg.segments);
            raw_bg.push((bg_begin, bg_end, bg.voices, segments));
        }
    }

    metadata.voices = resolve_ttml_voices(
        &declared_agents,
        &agent_idx_by_id,
        &mut raw_main,
        &mut raw_bg,
    );

    raw_main.sort_by_key(|(b, _, _, _)| *b);
    raw_bg.sort_by_key(|(b, _, _, _)| *b);

    let mut main_lines = Vec::with_capacity(raw_main.len());
    finalize_track_lines(LineKind::Main, &raw_main, metadata.length, &mut main_lines);
    normalize_main_overlaps(&mut main_lines);

    let mut bg_lines = Vec::with_capacity(raw_bg.len());
    finalize_track_lines(
        LineKind::Background,
        &raw_bg,
        metadata.length,
        &mut bg_lines,
    );
    normalize_bg_overlaps(&mut bg_lines);

    let mut raw_lines = Vec::with_capacity(main_lines.len() + bg_lines.len());
    raw_lines.extend(main_lines);
    raw_lines.extend(bg_lines);

    let raw_mlyr = RawMlyr {
        metadata,
        lyrics_offset: None,
        lines: raw_lines,
    };

    Ok(normalize_raw_mlyr(raw_mlyr)?)
}

fn is_empty_raw_segments(segs: &[(Option<Duration>, Option<Duration>, String)]) -> bool {
    segs.iter().all(|(_, _, t)| t.trim().is_empty())
}

fn close_prev_track_line(
    lines: &mut [(Duration, Option<Duration>, Vec<String>, Vec<Segment>)],
    ts: Duration,
) {
    if let Some(prev) = lines.last_mut() {
        if prev.1.is_none() && ts > prev.0 {
            prev.1 = Some(ts);
        }
    }
}

fn last_seg_offset(line: &RawLine) -> Duration {
    line.segments
        .last()
        .map(|s| s.offset)
        .unwrap_or(Duration::ZERO)
}

fn rebase_line_start(line: &mut RawLine, new_offset: Duration) {
    if new_offset <= line.offset {
        return;
    }
    let delta = new_offset - line.offset;
    let old_end = line.offset + line.duration;
    line.offset = new_offset;
    let mut last_seg = Duration::ZERO;
    for seg in &mut line.segments {
        let shifted = seg.offset.saturating_sub(delta).max(last_seg);
        seg.offset = shifted;
        last_seg = shifted;
    }
    line.duration = old_end
        .saturating_sub(new_offset)
        .max(MIN_LINE_DURATION)
        .max(last_seg);
}

fn normalize_bg_overlaps(bg_lines: &mut [RawLine]) {
    bg_lines.sort_by_key(|l| (l.offset, l.duration));
    for i in 1..bg_lines.len() {
        let prev_end = bg_lines[i - 1].offset + bg_lines[i - 1].duration;
        if bg_lines[i].offset < prev_end {
            let prev_min_dur = last_seg_offset(&bg_lines[i - 1]).max(MIN_LINE_DURATION);
            let prev_min_end = bg_lines[i - 1].offset + prev_min_dur;
            if bg_lines[i].offset >= prev_min_end {
                bg_lines[i - 1].duration = bg_lines[i].offset - bg_lines[i - 1].offset;
            } else {
                bg_lines[i - 1].duration = prev_min_dur;
                rebase_line_start(&mut bg_lines[i], prev_min_end);
            }
        }
    }
}

fn normalize_main_overlaps(main_lines: &mut Vec<RawLine>) {
    let max_iters = main_lines.len().saturating_mul(4).saturating_add(4);
    for _ in 0..max_iters {
        main_lines.sort_by_key(|l| (l.offset, l.duration));
        let mut changed = false;

        for i in 0..main_lines.len() {
            if i >= 1 {
                let prev_off = main_lines[i - 1].offset;
                let prev_end = prev_off + main_lines[i - 1].duration;
                let curr_off = main_lines[i].offset;
                let curr_end = curr_off + main_lines[i].duration;

                if curr_off < prev_end && curr_end < prev_end {
                    let prev_min_dur = last_seg_offset(&main_lines[i - 1]).max(MIN_LINE_DURATION);
                    let prev_min_end = prev_off + prev_min_dur;
                    if curr_end >= prev_min_end {
                        main_lines[i - 1].duration = curr_end - prev_off;
                    } else {
                        main_lines[i].duration = prev_end - curr_off;
                    }
                    changed = true;
                    break;
                }
            }

            if i >= 2 {
                let prev2_off = main_lines[i - 2].offset;
                let prev2_end = prev2_off + main_lines[i - 2].duration;
                let curr_off = main_lines[i].offset;

                if curr_off < prev2_end {
                    let prev2_min_dur = last_seg_offset(&main_lines[i - 2]).max(MIN_LINE_DURATION);
                    let prev2_min_end = prev2_off + prev2_min_dur;
                    if curr_off >= prev2_min_end {
                        main_lines[i - 2].duration = curr_off - prev2_off;
                    } else {
                        main_lines[i - 2].duration = prev2_min_dur;
                        rebase_line_start(&mut main_lines[i], prev2_min_end);
                    }
                    changed = true;
                    break;
                }
            }
        }

        if !changed {
            break;
        }
    }
}

fn resolve_ttml_voices(
    declared_agents: &[ParsedTtmlAgent],
    agent_idx_by_id: &HashMap<String, usize>,
    raw_main: &mut [(Duration, Option<Duration>, Vec<String>, Vec<Segment>)],
    raw_bg: &mut [(Duration, Option<Duration>, Vec<String>, Vec<Segment>)],
) -> Vec<RawVoiceDecl> {
    let mut used_ids: Vec<String> = Vec::new();
    for (_, _, voices, _) in raw_main.iter().chain(raw_bg.iter()) {
        for vid in voices {
            if !used_ids.contains(vid) {
                used_ids.push(vid.clone());
            }
        }
    }

    if used_ids.is_empty() {
        return Vec::new();
    }

    // Expand Apple Music `v1000` (or un-named group when other solo agents exist) into multi-voice lines
    let solo_ids: Vec<String> = used_ids
        .iter()
        .filter(|id| {
            let is_group_v1000 = id.as_str() == "v1000"
                && agent_idx_by_id.get(id.as_str()).is_none_or(|&idx| {
                    declared_agents[idx].kind == AgentKind::Group
                        && declared_agents[idx].names.is_empty()
                });
            !is_group_v1000
        })
        .cloned()
        .collect();

    if !solo_ids.is_empty() && used_ids.iter().any(|id| id == "v1000") {
        let group_target: Vec<String> = solo_ids.iter().take(3).cloned().collect();
        for (_, _, voices, _) in raw_main.iter_mut().chain(raw_bg.iter_mut()) {
            if voices.iter().any(|v| v == "v1000") {
                let mut next = Vec::new();
                for v in voices.iter() {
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
                *voices = next;
            }
        }
        used_ids.retain(|id| id != "v1000");
    }

    // Order declared agents first, then any undeclared IDs encountered on lines
    let mut ordered_used: Vec<String> = Vec::new();
    for agent in declared_agents {
        if used_ids.contains(&agent.id) && !ordered_used.contains(&agent.id) {
            ordered_used.push(agent.id.clone());
        }
    }
    for id in &used_ids {
        if !ordered_used.contains(id) {
            ordered_used.push(id.clone());
        }
    }

    let used_set: HashSet<&str> = ordered_used.iter().map(String::as_str).collect();
    let mut decls = Vec::new();

    for (pos, id) in ordered_used.iter().enumerate() {
        let role = match pos {
            0 => VoiceRole::Primary,
            1 => VoiceRole::Secondary,
            _ => VoiceRole::Tertiary,
        };

        if let Some(&idx) = agent_idx_by_id.get(id.as_str()) {
            let agent = &declared_agents[idx];
            let mut entries: Vec<(AgentKind, String)> = Vec::new();

            if let Some(ref actor_id) = agent.actor {
                if !used_set.contains(actor_id.as_str()) {
                    if let Some(&actor_idx) = agent_idx_by_id.get(actor_id.as_str()) {
                        for actor_name in &declared_agents[actor_idx].names {
                            entries.push((AgentKind::Person, actor_name.clone()));
                        }
                    }
                }
            }
            for name in &agent.names {
                entries.push((agent.kind, name.clone()));
            }

            if entries.is_empty() {
                decls.push(RawVoiceDecl {
                    id: id.clone(),
                    role: Some(role),
                    kind: Some(agent.kind),
                    singer: None,
                });
            } else {
                for (i, (k, name)) in entries.into_iter().take(4).enumerate() {
                    decls.push(RawVoiceDecl {
                        id: id.clone(),
                        role: if i == 0 { Some(role) } else { None },
                        kind: Some(k),
                        singer: Some(name),
                    });
                }
            }
        } else {
            decls.push(RawVoiceDecl {
                id: id.clone(),
                role: Some(role),
                kind: Some(AgentKind::Person),
                singer: None,
            });
        }
    }

    decls
}

fn parse_ttml_metadata(
    meta_el: &XmlElement,
    metadata: &mut RawMetadata,
    artists: &mut Vec<String>,
    songwriters: &mut Vec<String>,
    declared_agents: &mut Vec<ParsedTtmlAgent>,
    agent_idx_by_id: &mut HashMap<String, usize>,
) {
    for child in meta_el.children.iter().filter_map(as_element) {
        match child.local_name() {
            "title" => {
                let text = child.text_content().trim().to_string();
                if !text.is_empty() && metadata.title.is_none() {
                    metadata.title = Some(text);
                }
            }
            "agent" => register_ttml_agent(child, declared_agents, agent_idx_by_id),
            "meta" => {
                let Some(key) = child.attr("key").map(str::trim).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let attr_val = child
                    .attr("value")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let text_body = {
                    let t = child.text_content();
                    let trimmed = t.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                };

                match key {
                    "musicName" => {
                        if let Some(val) = attr_val.or(text_body) {
                            metadata.title = Some(val);
                        }
                    }
                    "artists" => {
                        if let Some(val) = attr_val.or(text_body) {
                            artists.push(val);
                        }
                    }
                    "album" => {
                        if let Some(val) = attr_val.or(text_body) {
                            metadata.album = Some(val);
                        }
                    }
                    "isrc"
                    | "appleMusicId"
                    | "ncmMusicId"
                    | "qqMusicId"
                    | "spotifyId"
                    | "lrclib"
                    | "musixmatch"
                    | "musixmatch_commontrack"
                    | "youtube"
                    | "tidal" => {
                        if let Some(content) = text_body.or(attr_val) {
                            let src = Source::new("id", key.to_string(), content);
                            if !metadata.sources.contains(&src) {
                                metadata.sources.push(src);
                            }
                        }
                    }
                    _ => {
                        if let Ok(src) = Source::with_name_or_content(key, attr_val, text_body)
                            && src.validate().is_ok()
                            && !metadata.sources.contains(&src)
                        {
                            metadata.sources.push(src);
                        }
                    }
                }
            }
            "iTunesMetadata" | "metadata" => {
                for sub in child.children.iter().filter_map(as_element) {
                    if sub.local_name() == "songwriters" {
                        for sw in sub.children.iter().filter_map(as_element) {
                            if sw.local_name() == "songwriter" {
                                let name = sw.text_content().trim().to_string();
                                if !name.is_empty() {
                                    songwriters.push(name);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn register_ttml_agent(
    child: &XmlElement,
    declared_agents: &mut Vec<ParsedTtmlAgent>,
    agent_idx_by_id: &mut HashMap<String, usize>,
) {
    let Some(id) = child.attr_exact_or_prefixed("xml", "id").map(str::trim) else {
        return;
    };
    if id.is_empty() {
        return;
    }

    let kind = match child.attr("type").unwrap_or("person").trim() {
        "character" => AgentKind::Character,
        "group" | "organization" => AgentKind::Group,
        _ => AgentKind::Person,
    };

    let mut names = Vec::new();
    let mut actor = None;
    for sub in child.children.iter().filter_map(as_element) {
        match sub.local_name() {
            "name" => {
                let n = sub.text_content().trim().to_string();
                if !n.is_empty() && !names.contains(&n) {
                    names.push(n);
                }
            }
            "actor" => {
                if actor.is_none() {
                    actor = sub
                        .attr("agent")
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                }
            }
            _ => {}
        }
    }

    if let Some(&idx) = agent_idx_by_id.get(id) {
        let existing = &mut declared_agents[idx];
        for n in names {
            if !existing.names.contains(&n) {
                existing.names.push(n);
            }
        }
        if existing.actor.is_none() {
            existing.actor = actor;
        }
    } else {
        let idx = declared_agents.len();
        agent_idx_by_id.insert(id.to_string(), idx);
        declared_agents.push(ParsedTtmlAgent {
            id: id.to_string(),
            kind,
            names,
            actor,
        });
    }
}

fn collect_body_paragraphs(
    el: &XmlElement,
    inherited_begin: Option<Duration>,
    inherited_end: Option<Duration>,
    out: &mut Vec<(ParsedP, Option<Duration>)>,
) -> Result<(), ConversionError> {
    for child in el.children.iter().filter_map(as_element) {
        match child.local_name() {
            "div" => {
                let div_begin = child
                    .attr("begin")
                    .map(parse_ttml_time)
                    .transpose()?
                    .flatten()
                    .or(inherited_begin);
                let div_end = resolve_end_or_dur(child, div_begin)?.or(inherited_end);
                collect_body_paragraphs(child, div_begin, div_end, out)?;
            }
            "p" => {
                let p = parse_paragraph(child, inherited_begin)?;
                if p.begin.is_some() || !p.main_segments.is_empty() || !p.bg_items.is_empty() {
                    out.push((p, inherited_end));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn parse_agent_attr(el: &XmlElement) -> Vec<String> {
    el.attr_exact_or_prefixed("ttm", "agent")
        .map(|s| s.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default()
}

fn parse_paragraph(
    p_el: &XmlElement,
    inherited_begin: Option<Duration>,
) -> Result<ParsedP, ConversionError> {
    let begin = p_el
        .attr("begin")
        .map(parse_ttml_time)
        .transpose()?
        .flatten()
        .or(inherited_begin);
    let end = resolve_end_or_dur(p_el, begin)?;
    let voices = parse_agent_attr(p_el);

    let mut main_segments = Vec::new();
    let mut bg_items = Vec::new();
    collect_inline_nodes(
        &p_el.children,
        begin,
        &voices,
        &mut main_segments,
        &mut bg_items,
    )?;

    if main_segments
        .iter()
        .all(|(b, e, t)| b.is_none() && e.is_none() && t.trim().is_empty())
    {
        main_segments.clear();
    } else {
        main_segments.retain(|(b, e, t)| b.is_some() || e.is_some() || !t.is_empty());
    }

    Ok(ParsedP {
        begin,
        end,
        voices,
        main_segments,
        bg_items,
    })
}

fn is_ignored_inline_element(el: &XmlElement) -> bool {
    if el.local_name() == "br" {
        return false;
    }
    if el.local_name() != "span" {
        return true;
    }
    let role = el.attr_exact_or_prefixed("ttm", "role").unwrap_or("");
    if matches!(
        role,
        "x-translation" | "x-roman" | "x-bg" | "lyric:background"
    ) {
        return true;
    }
    let ruby_role = el.attr_exact_or_prefixed("tts", "ruby").unwrap_or("");
    matches!(ruby_role, "text" | "delimiter")
}

fn has_following_main_content(nodes: &[XmlNode]) -> bool {
    nodes.iter().any(|n| match n {
        XmlNode::Text(t) => !t.trim().is_empty(),
        XmlNode::Element(el) => !is_ignored_inline_element(el),
    })
}

fn collect_inline_nodes(
    nodes: &[XmlNode],
    parent_begin: Option<Duration>,
    parent_voices: &[String],
    segments: &mut Vec<(Option<Duration>, Option<Duration>, String)>,
    bg_items: &mut Vec<ParsedBg>,
) -> Result<(), ConversionError> {
    for (idx, node) in nodes.iter().enumerate() {
        match node {
            XmlNode::Text(raw_text) => {
                let has_newline = raw_text.contains('\n') || raw_text.contains('\r');
                let mut text = if has_newline {
                    if raw_text.trim().is_empty() {
                        if segments.is_empty() || !has_following_main_content(&nodes[idx + 1..]) {
                            continue;
                        }
                        " ".to_string()
                    } else {
                        let mut norm = normalize_multiline_xml_text(raw_text);
                        if segments.is_empty() {
                            norm = norm.trim_start().to_string();
                        }
                        if !has_following_main_content(&nodes[idx + 1..]) {
                            norm = norm.trim_end().to_string();
                        }
                        norm
                    }
                } else {
                    raw_text.clone()
                };

                if text.is_empty() {
                    continue;
                }
                if text.chars().all(|c| c == ' ') {
                    if let Some(prev) = segments.last_mut() {
                        if !(has_newline && prev.2.ends_with(' ')) {
                            prev.2.push_str(&text);
                        }
                        continue;
                    }
                    if has_newline {
                        continue;
                    }
                }
                if has_newline
                    && text.starts_with(' ')
                    && segments.last().is_some_and(|prev| prev.2.ends_with(' '))
                {
                    text = text.trim_start().to_string();
                }
                if !text.is_empty() {
                    segments.push((None, None, text));
                }
            }
            XmlNode::Element(el) => {
                if el.local_name() == "br" {
                    if let Some(prev) = segments.last_mut() {
                        prev.2.push(' ');
                    } else {
                        segments.push((None, None, " ".to_string()));
                    }
                    continue;
                }
                if el.local_name() != "span" {
                    continue;
                }

                let role = el.attr_exact_or_prefixed("ttm", "role").unwrap_or("");
                if matches!(role, "x-translation" | "x-roman") {
                    continue;
                }
                let ruby_role = el.attr_exact_or_prefixed("tts", "ruby").unwrap_or("");
                if matches!(ruby_role, "text" | "delimiter") {
                    continue;
                }

                if matches!(role, "x-bg" | "lyric:background") {
                    let bg_begin = el.attr("begin").map(parse_ttml_time).transpose()?.flatten();
                    let bg_end_attr = el.attr("end").map(parse_ttml_time).transpose()?.flatten();
                    let bg_dur_attr = el.attr("dur").map(parse_ttml_time).transpose()?.flatten();
                    let bg_voices = {
                        let own = parse_agent_attr(el);
                        if own.is_empty() {
                            parent_voices.to_vec()
                        } else {
                            own
                        }
                    };

                    let mut bg_segs = Vec::new();
                    let mut nested_bgs = Vec::new();
                    collect_inline_nodes(
                        &el.children,
                        bg_begin.or(parent_begin),
                        &bg_voices,
                        &mut bg_segs,
                        &mut nested_bgs,
                    )?;
                    bg_segs.retain(|(b, e, t)| b.is_some() || e.is_some() || !t.is_empty());
                    if !bg_segs.is_empty() || bg_begin.is_some() {
                        let first_span_begin = bg_segs.iter().find_map(|(b, _, _)| *b);
                        let resolved_begin = bg_begin.or(first_span_begin).or(parent_begin);
                        let bg_end = bg_end_attr.or_else(|| {
                            bg_dur_attr.and_then(|d| resolved_begin.map(|b| b.saturating_add(d)))
                        });
                        bg_items.push(ParsedBg {
                            begin: bg_begin,
                            end: bg_end,
                            voices: bg_voices,
                            segments: bg_segs,
                        });
                    }
                    bg_items.extend(nested_bgs);
                    continue;
                }

                let span_begin = el.attr("begin").map(parse_ttml_time).transpose()?.flatten();
                let span_end = resolve_end_or_dur(el, span_begin.or(parent_begin))?;

                let has_child_spans = el
                    .children
                    .iter()
                    .filter_map(as_element)
                    .any(|c| c.local_name() == "span");

                if has_child_spans && span_begin.is_none() {
                    collect_inline_nodes(
                        &el.children,
                        parent_begin,
                        parent_voices,
                        segments,
                        bg_items,
                    )?;
                } else {
                    let span_text = extract_span_text(el);
                    if !span_text.is_empty() || span_begin.is_some() {
                        if let Some(last) = segments.last_mut() {
                            if last.0.is_none() && last.1.is_none() && last.2.trim().is_empty() {
                                let prefix = std::mem::take(&mut last.2);
                                segments.pop();
                                segments.push((
                                    span_begin,
                                    span_end,
                                    format!("{prefix}{span_text}"),
                                ));
                                continue;
                            }
                        }
                        segments.push((span_begin, span_end, span_text));
                    }
                }
            }
        }
    }
    Ok(())
}

fn extract_span_text(el: &XmlElement) -> String {
    let mut out = String::new();
    for child in &el.children {
        match child {
            XmlNode::Text(t) => {
                if t.contains('\n') || t.contains('\r') {
                    if !t.trim().is_empty() {
                        out.push_str(&normalize_multiline_xml_text(t));
                    }
                } else {
                    out.push_str(t);
                }
            }
            XmlNode::Element(sub) => {
                let role = sub.attr_exact_or_prefixed("ttm", "role").unwrap_or("");
                let ruby = sub.attr_exact_or_prefixed("tts", "ruby").unwrap_or("");
                if matches!(
                    role,
                    "x-translation" | "x-roman" | "x-bg" | "lyric:background"
                ) || matches!(ruby, "text" | "delimiter")
                {
                    continue;
                }
                if sub.local_name() == "br" {
                    out.push(' ');
                } else {
                    out.push_str(&extract_span_text(sub));
                }
            }
        }
    }
    out
}

fn normalize_multiline_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.chars() {
        if ch == '\n' || ch == '\r' || ch == '\t' || ch == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out
}

fn build_segments(
    line_begin: Duration,
    raw_segs: Vec<(Option<Duration>, Option<Duration>, String)>,
) -> Vec<Segment> {
    let mut result: Vec<Segment> = Vec::with_capacity(raw_segs.len());
    let mut last_offset = Duration::ZERO;

    for (begin_opt, _, text) in raw_segs {
        if let Some(begin) = begin_opt {
            let rel = begin.saturating_sub(line_begin).max(last_offset);
            last_offset = rel;
            result.push(Segment { offset: rel, text });
        } else if let Some(prev) = result.last_mut() {
            prev.text.push_str(&text);
        } else {
            result.push(Segment {
                offset: Duration::ZERO,
                text,
            });
        }
    }
    result
}

fn finalize_track_lines(
    kind: LineKind,
    items: &[(Duration, Option<Duration>, Vec<String>, Vec<Segment>)],
    track_length: Option<Duration>,
    out: &mut Vec<RawLine>,
) {
    for (i, (offset, explicit_end, voices, segments)) in items.iter().enumerate() {
        let last_seg_offset = segments.last().map(|s| s.offset).unwrap_or(Duration::ZERO);
        let duration = if let Some(end) = explicit_end {
            end.saturating_sub(*offset)
                .max(MIN_LINE_DURATION)
                .max(last_seg_offset)
        } else if let Some((next_offset, _, _, _)) = items.get(i + 1) {
            let delta = next_offset.saturating_sub(*offset);
            if delta.is_zero() {
                MIN_LINE_DURATION.max(last_seg_offset)
            } else {
                delta.max(last_seg_offset)
            }
        } else {
            match track_length {
                Some(len) if len > *offset => (len - *offset)
                    .min(DEFAULT_TAIL_DURATION)
                    .max(MIN_LINE_DURATION)
                    .max(last_seg_offset),
                _ => DEFAULT_TAIL_DURATION.max(last_seg_offset),
            }
        };

        out.push(RawLine {
            kind,
            offset: *offset,
            duration,
            voices: voices.clone(),
            segments: segments.clone(),
        });
    }
}
