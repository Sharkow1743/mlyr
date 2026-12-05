use std::collections::HashMap;
use std::time::Duration;

use crate::model::{
    AgentKind, Line, LineKind, Lyrics, Metadata, Mlyr, Segment, Singer, Source, Voice, VoiceId,
    VoiceRole,
};
use crate::validation::ValidationError;

use super::{FormatError, SignedTimestamp};

const MAX_VOICES: usize = 3;
const MAX_SINGERS_PER_VOICE: usize = 4;

#[allow(dead_code)]
pub(crate) struct RawMlyr {
    pub(crate) metadata: RawMetadata,
    pub(crate) lyrics_offset: Option<SignedTimestamp>,
    pub(crate) lines: Vec<RawLine>,
}

#[allow(dead_code)]
#[derive(Default)]
pub(crate) struct RawMetadata {
    pub(crate) title: Option<String>,
    pub(crate) artist: Option<String>,
    pub(crate) album: Option<String>,
    pub(crate) length: Option<Duration>,
    pub(crate) voices: Vec<RawVoiceDecl>,
    pub(crate) sources: Vec<Source>,
}

#[allow(dead_code)]
pub(crate) struct RawVoiceDecl {
    pub(crate) id: String,
    pub(crate) role: Option<VoiceRole>,
    pub(crate) kind: Option<AgentKind>,
    pub(crate) singer: Option<String>,
}

#[allow(dead_code)]
pub(crate) struct RawLine {
    pub(crate) kind: LineKind,
    pub(crate) offset: Duration,
    pub(crate) duration: Duration,
    pub(crate) voices: Vec<String>,
    pub(crate) segments: Vec<Segment>,
}

pub(crate) fn resolve_default_voice(voices: &[Voice]) -> VoiceId {
    if let Some(explicit) = voices.iter().find(|v| v.id.is_default()) {
        return explicit.id.clone();
    }
    if let Some(first_primary) = voices.iter().find(|v| v.role == VoiceRole::Primary) {
        return first_primary.id.clone();
    }
    if let Some(first_any) = voices.first() {
        return first_any.id.clone();
    }
    VoiceId::default_id()
}

#[allow(dead_code)]
pub(crate) fn normalize_raw_mlyr(raw: RawMlyr) -> Result<Mlyr, FormatError> {
    let voices = build_voice_table(raw.metadata.voices)?;
    let has_explicit_default = voices.iter().any(|decl| decl.id.is_default());
    let default_target = resolve_default_voice(&voices);

    let metadata = Metadata {
        title: raw.metadata.title,
        artist: raw.metadata.artist,
        album: raw.metadata.album,
        length: raw.metadata.length,
        voices,
        sources: raw.metadata.sources,
    };

    let mut lines = Vec::with_capacity(raw.lines.len());
    for rl in raw.lines {
        let line_voices = if rl.voices.is_empty() {
            vec![default_target.clone()]
        } else {
            let mut resolved = Vec::with_capacity(rl.voices.len());
            for v in rl.voices {
                let vid = VoiceId::new(v)?;
                let target =
                    if vid.is_default() && !has_explicit_default && !metadata.voices.is_empty() {
                        default_target.clone()
                    } else {
                        vid
                    };
                if !resolved.contains(&target) {
                    resolved.push(target);
                }
            }
            resolved
        };

        lines.push(Line {
            kind: rl.kind,
            offset: rl.offset,
            duration: rl.duration,
            voices: line_voices,
            segments: rl.segments,
        });
    }

    if let Some(global) = raw.lyrics_offset {
        if !lines.is_empty() && !global.magnitude.is_zero() {
            if global.negative {
                let min_offset = lines
                    .iter()
                    .map(|l| l.offset)
                    .min()
                    .unwrap_or(Duration::ZERO);
                let shift = global.magnitude.min(min_offset);
                for line in &mut lines {
                    line.offset -= shift;
                }
            } else {
                for line in &mut lines {
                    line.offset += global.magnitude;
                }
            }
        }
    }

    lines.sort_by_key(|l| (l.offset, l.duration));

    let mlyr = Mlyr {
        metadata,
        lyrics: Lyrics { lines },
    };
    mlyr.validate()?;
    Ok(mlyr)
}

fn build_voice_table(decls: Vec<RawVoiceDecl>) -> Result<Vec<Voice>, ValidationError> {
    let mut voices: Vec<Voice> = Vec::new();
    let mut index_by_id: HashMap<String, usize> = HashMap::new();

    for decl in decls {
        let id = VoiceId::new(decl.id)?;
        let lower_id = id.as_str().to_ascii_lowercase();
        let singer_name = decl
            .singer
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        if let Some(&idx) = index_by_id.get(&lower_id) {
            let existing = &mut voices[idx];
            if existing.id != id {
                return Err(ValidationError::DuplicateVoiceId { id });
            }
            if let Some(role) = decl.role {
                if existing.role != role {
                    return Err(ValidationError::ConflictingVoiceRole {
                        id,
                        existing: existing.role,
                        conflicting: role,
                    });
                }
            }
            let entry_kind = decl.kind.unwrap_or(existing.kind);
            if let Some(name) = singer_name {
                if existing
                    .singers
                    .iter()
                    .any(|s| s.name.eq_ignore_ascii_case(&name) && s.kind == entry_kind)
                {
                    return Err(ValidationError::DuplicateSinger { id, name });
                }
                if existing.singers.len() >= MAX_SINGERS_PER_VOICE {
                    return Err(ValidationError::TooManySingers {
                        id,
                        count: existing.singers.len() + 1,
                    });
                }
                existing.singers.push(Singer::new(name, entry_kind));
            }
        } else {
            if voices.len() >= MAX_VOICES {
                return Err(ValidationError::TooManyVoices {
                    count: voices.len() + 1,
                });
            }
            let role = decl
                .role
                .ok_or_else(|| ValidationError::MissingVoiceRole { id: id.clone() })?;
            let kind = decl.kind.unwrap_or(AgentKind::Person);
            let mut voice = Voice::with_kind(id.clone(), role, kind);
            if let Some(name) = singer_name {
                voice.singers.push(Singer::new(name, kind));
            }
            index_by_id.insert(lower_id, voices.len());
            voices.push(voice);
        }
    }

    Ok(voices)
}
