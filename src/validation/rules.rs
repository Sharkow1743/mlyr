use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::model::{AgentKind, Line, LineKind, Metadata, Mlyr, Source, VoiceId, VoiceRole};

use super::ValidationError;

pub(crate) const MAX_VOICES: usize = 3;
pub(crate) const MAX_SINGERS_PER_VOICE: usize = 4;
const MAX_SOURCES: usize = 64;
const MAX_TEXT_FIELD_LEN: usize = 512;
const MAX_SINGER_NAME_LEN: usize = 128;
const MAX_SOURCE_KIND_LEN: usize = 64;
const MAX_SOURCE_CONTENT_LEN: usize = 2048;

impl Mlyr {
    /// Validates the document against all MLYR invariants, metadata bounds,
    /// voice rules, segment bounds, and line concurrency constraints
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.metadata.is_empty() && self.lyrics.lines.is_empty() {
            return Err(ValidationError::EmptyDocument);
        }

        self.metadata.validate()?;

        if !self.metadata.voices.is_empty() && self.lyrics.lines.is_empty() {
            return Err(ValidationError::VoicesWithoutLyrics);
        }

        let mut used_voices: HashSet<&VoiceId> = HashSet::new();
        let mut prev_sort_key: Option<(Duration, Duration)> = None;
        let mut prev2_main_end: Option<Duration> = None;
        let mut prev1_main: Option<(Duration, Duration)> = None;
        let mut prev_bg_end: Option<Duration> = None;

        for line in &self.lyrics.lines {
            validate_line_voices(&self.metadata, line, &mut used_voices)?;
            line.validate_local()?;

            let line_end = line.offset + line.duration;
            if let Some(track_length) = self.metadata.length {
                if line_end > track_length {
                    return Err(ValidationError::LineExceedsTrackLength {
                        kind: line.kind,
                        offset: line.offset,
                        line_end,
                        track_length,
                    });
                }
            }

            let key = (line.offset, line.duration);
            if let Some(prev_key) = prev_sort_key {
                if key < prev_key {
                    return Err(ValidationError::LinesOutOfOrder);
                }
            }
            prev_sort_key = Some(key);

            match line.kind {
                LineKind::Main => {
                    validate_main_step(prev2_main_end, prev1_main, line.offset, line_end)?;
                    prev2_main_end = prev1_main.map(|(_, end)| end);
                    prev1_main = Some((line.offset, line_end));
                }
                LineKind::Background => {
                    validate_bg_step(prev_bg_end, line.offset)?;
                    prev_bg_end = Some(line_end);
                }
            }
        }

        for voice in &self.metadata.voices {
            if !used_voices.contains(&voice.id) {
                return Err(ValidationError::UnusedVoice {
                    id: voice.id.clone(),
                });
            }
        }

        Ok(())
    }
}

impl Metadata {
    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_optional_text("title", self.title.as_deref(), MAX_TEXT_FIELD_LEN)?;
        validate_optional_text("artist", self.artist.as_deref(), MAX_TEXT_FIELD_LEN)?;
        validate_optional_text("album", self.album.as_deref(), MAX_TEXT_FIELD_LEN)?;

        if let Some(length) = self.length {
            if length < Duration::from_millis(1) {
                return Err(ValidationError::NonPositiveTrackLength);
            }
        }

        if self.sources.len() > MAX_SOURCES {
            return Err(ValidationError::TooManySources {
                count: self.sources.len(),
                max: MAX_SOURCES,
            });
        }

        let mut seen_sources: Vec<&Source> = Vec::with_capacity(self.sources.len());
        for source in &self.sources {
            source.validate()?;
            if seen_sources.contains(&source) {
                return Err(ValidationError::DuplicateSource);
            }
            seen_sources.push(source);
        }

        if self.voices.len() > MAX_VOICES {
            return Err(ValidationError::TooManyVoices {
                count: self.voices.len(),
            });
        }

        let mut seen_ids: HashMap<String, VoiceRole> = HashMap::with_capacity(self.voices.len());
        let mut has_primary = false;
        let mut has_secondary = false;
        let mut has_tertiary = false;

        for voice in &self.voices {
            // Re-validate raw VoiceId invariants in case constructed via deserialization or struct literal
            let _ = VoiceId::new(voice.id.as_str())?;

            let lower_id = voice.id.as_str().to_ascii_lowercase();
            if let Some(&existing_role) = seen_ids.get(&lower_id) {
                if existing_role != voice.role {
                    return Err(ValidationError::ConflictingVoiceRole {
                        id: voice.id.clone(),
                        existing: existing_role,
                        conflicting: voice.role,
                    });
                }
                return Err(ValidationError::DuplicateVoiceId {
                    id: voice.id.clone(),
                });
            }
            seen_ids.insert(lower_id, voice.role);

            if voice.id.is_default() && voice.role != VoiceRole::Primary {
                return Err(ValidationError::InvalidDefaultVoiceRole { role: voice.role });
            }

            match voice.role {
                VoiceRole::Primary => {
                    if has_primary {
                        return Err(ValidationError::DuplicateVoiceRole {
                            role: VoiceRole::Primary,
                        });
                    }
                    has_primary = true;
                }
                VoiceRole::Secondary => {
                    if has_secondary {
                        return Err(ValidationError::DuplicateVoiceRole {
                            role: VoiceRole::Secondary,
                        });
                    }
                    has_secondary = true;
                }
                VoiceRole::Tertiary => {
                    if has_tertiary {
                        return Err(ValidationError::DuplicateVoiceRole {
                            role: VoiceRole::Tertiary,
                        });
                    }
                    has_tertiary = true;
                }
            }

            if voice.singers.len() > MAX_SINGERS_PER_VOICE {
                return Err(ValidationError::TooManySingers {
                    id: voice.id.clone(),
                    count: voice.singers.len(),
                });
            }

            let mut seen_singers: HashSet<(String, AgentKind)> =
                HashSet::with_capacity(voice.singers.len());
            for singer in &voice.singers {
                let trimmed = singer.name.trim();
                if trimmed.is_empty() {
                    return Err(ValidationError::EmptyVoiceSinger {
                        id: voice.id.clone(),
                    });
                }
                if trimmed.len() > MAX_SINGER_NAME_LEN {
                    return Err(ValidationError::InvalidVoiceSinger {
                        id: voice.id.clone(),
                        reason: "exceeds maximum length",
                    });
                }
                if trimmed.chars().any(|c| c.is_control()) {
                    return Err(ValidationError::InvalidVoiceSinger {
                        id: voice.id.clone(),
                        reason: "contains control characters",
                    });
                }
                if !seen_singers.insert((trimmed.to_ascii_lowercase(), singer.kind)) {
                    return Err(ValidationError::DuplicateSinger {
                        id: voice.id.clone(),
                        name: trimmed.to_string(),
                    });
                }
            }
        }

        if (has_secondary || has_tertiary) && !has_primary {
            return Err(ValidationError::MissingPrimaryVoice);
        }
        if has_tertiary && !has_secondary {
            return Err(ValidationError::MissingSecondaryVoice);
        }

        Ok(())
    }
}

impl Source {
    pub fn validate(&self) -> Result<(), ValidationError> {
        let kind = self.kind.trim();
        if kind.is_empty() {
            return Err(ValidationError::EmptySourceType);
        }
        if kind.len() > MAX_SOURCE_KIND_LEN
            || !kind
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(ValidationError::InvalidSourceKind {
                kind: self.kind.clone(),
            });
        }

        if let Some(ref name) = self.name {
            let trimmed = name.trim();
            if trimmed.len() > MAX_TEXT_FIELD_LEN {
                return Err(ValidationError::InvalidSourceField {
                    field: "name",
                    reason: "exceeds maximum length",
                });
            }
            if trimmed.chars().any(|c| c.is_control()) {
                return Err(ValidationError::InvalidSourceField {
                    field: "name",
                    reason: "contains control characters",
                });
            }
        }

        if let Some(ref content) = self.content {
            let trimmed = content.trim();
            if trimmed.len() > MAX_SOURCE_CONTENT_LEN {
                return Err(ValidationError::InvalidSourceField {
                    field: "content",
                    reason: "exceeds maximum length",
                });
            }
            if trimmed.chars().any(|c| c.is_control()) {
                return Err(ValidationError::InvalidSourceField {
                    field: "content",
                    reason: "contains control characters",
                });
            }
        }

        let has_name = self.name.as_deref().is_some_and(|n| !n.trim().is_empty());
        let has_content = self
            .content
            .as_deref()
            .is_some_and(|c| !c.trim().is_empty());

        if !has_name && !has_content {
            return Err(ValidationError::EmptySourceAttribution);
        }

        Ok(())
    }
}

impl Line {
    /// Validates internal consistency of a single line (voices non-empty & unique,
    /// non-empty text, duration > 0, no overflow, segments monotonic and bounded)
    pub fn validate_local(&self) -> Result<(), ValidationError> {
        if self.voices.is_empty() {
            return Err(ValidationError::LineMissingVoices {
                kind: self.kind,
                offset: self.offset,
            });
        }
        if self.voices.len() > MAX_VOICES {
            return Err(ValidationError::TooManyLineVoices {
                kind: self.kind,
                offset: self.offset,
                count: self.voices.len(),
            });
        }
        let mut seen_voices: HashSet<&VoiceId> = HashSet::with_capacity(self.voices.len());
        for vid in &self.voices {
            if !seen_voices.insert(vid) {
                return Err(ValidationError::DuplicateLineVoice {
                    kind: self.kind,
                    offset: self.offset,
                    id: vid.clone(),
                });
            }
        }

        if self.duration < Duration::from_millis(1) {
            return Err(ValidationError::NonPositiveDuration {
                kind: self.kind,
                offset: self.offset,
            });
        }

        if self.offset.checked_add(self.duration).is_none() {
            return Err(ValidationError::TimestampOverflow {
                kind: self.kind,
                offset: self.offset,
                duration: self.duration,
            });
        }

        if self.segments.is_empty() || self.segments.iter().all(|s| s.text.trim().is_empty()) {
            return Err(ValidationError::EmptyLine {
                kind: self.kind,
                offset: self.offset,
            });
        }

        let mut last_val = Duration::ZERO;
        for seg in &self.segments {
            if seg.offset < last_val {
                return Err(ValidationError::SegmentOffsetDecreasing {
                    line_offset: self.offset,
                    previous: last_val,
                    current: seg.offset,
                });
            }
            if seg.offset > self.duration {
                return Err(ValidationError::SegmentOutOfBounds {
                    line_offset: self.offset,
                    duration: self.duration,
                    segment_offset: seg.offset,
                });
            }
            last_val = seg.offset;
        }

        Ok(())
    }
}

fn validate_optional_text(
    field: &'static str,
    value: Option<&str>,
    max_len: usize,
) -> Result<(), ValidationError> {
    if let Some(s) = value {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(ValidationError::EmptyMetadataField { field });
        }
        if trimmed.len() > max_len {
            return Err(ValidationError::InvalidMetadataField {
                field,
                reason: "exceeds maximum length",
            });
        }
        if trimmed.chars().any(|c| c.is_control()) {
            return Err(ValidationError::InvalidMetadataField {
                field,
                reason: "contains control characters",
            });
        }
    }
    Ok(())
}

fn validate_line_voices<'a>(
    metadata: &'a Metadata,
    line: &'a Line,
    used_voices: &mut HashSet<&'a VoiceId>,
) -> Result<(), ValidationError> {
    if metadata.voices.is_empty() {
        for vid in &line.voices {
            if !vid.is_default() {
                return Err(ValidationError::UnknownVoice { id: vid.clone() });
            }
        }
    } else {
        for vid in &line.voices {
            if !metadata.voices.iter().any(|v| &v.id == vid) {
                return Err(ValidationError::UnknownVoice { id: vid.clone() });
            }
            used_voices.insert(vid);
        }
    }
    Ok(())
}

fn validate_main_step(
    prev2_end: Option<Duration>,
    prev1: Option<(Duration, Duration)>,
    curr_offset: Duration,
    curr_end: Duration,
) -> Result<(), ValidationError> {
    if let Some((prev_offset, prev_end)) = prev1 {
        if curr_offset < prev_end && curr_end < prev_end {
            return Err(ValidationError::MainLineNested {
                prev_offset,
                prev_end,
                curr_offset,
                curr_end,
            });
        }
    }

    if let Some(p2_end) = prev2_end {
        if curr_offset < p2_end {
            return Err(ValidationError::TooManyActiveMainLines {
                prev2_end: p2_end,
                curr_offset,
            });
        }
    }

    Ok(())
}

fn validate_bg_step(
    prev_end: Option<Duration>,
    curr_offset: Duration,
) -> Result<(), ValidationError> {
    if let Some(p_end) = prev_end {
        if curr_offset < p_end {
            return Err(ValidationError::BgLineOverlap {
                prev_end: p_end,
                curr_offset,
            });
        }
    }
    Ok(())
}
