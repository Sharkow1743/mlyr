use std::time::Duration;

use crate::model::{Line, LineKind, Segment, VoiceId};
use crate::validation::ValidationError;

use super::IntoOffset;

pub struct LineBuilder {
    kind: LineKind,
    offset: Duration,
    duration: Duration,
    voices: Vec<VoiceId>,
    segments: Vec<Segment>,
}

impl LineBuilder {
    pub fn new<O: IntoOffset, D: IntoOffset>(offset: O, duration: D) -> Self {
        Self {
            kind: LineKind::Main,
            offset: offset.into_offset().unwrap_or(Duration::ZERO),
            duration: duration.into_offset().unwrap_or(Duration::ZERO),
            voices: Vec::new(),
            segments: Vec::new(),
        }
    }

    pub fn main<O: IntoOffset, D: IntoOffset>(offset: O, duration: D) -> Self {
        Self::new(offset, duration)
    }

    pub fn background<O: IntoOffset, D: IntoOffset>(offset: O, duration: D) -> Self {
        Self {
            kind: LineKind::Background,
            offset: offset.into_offset().unwrap_or(Duration::ZERO),
            duration: duration.into_offset().unwrap_or(Duration::ZERO),
            voices: Vec::new(),
            segments: Vec::new(),
        }
    }

    pub fn kind(mut self, kind: LineKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn voice(mut self, voice: VoiceId) -> Self {
        self.voices = vec![voice];
        self
    }

    pub fn add_voice(mut self, voice: VoiceId) -> Self {
        self.voices.push(voice);
        self
    }

    pub fn voices(mut self, voices: impl IntoIterator<Item = VoiceId>) -> Self {
        self.voices = voices.into_iter().collect();
        self
    }

    pub fn add_segment<T: IntoOffset>(mut self, offset: T, text: impl Into<String>) -> Self {
        self.segments.push(Segment {
            offset: offset.into_offset().unwrap_or(Duration::ZERO),
            text: text.into(),
        });
        self
    }

    pub fn add_segments(mut self, segments: impl IntoIterator<Item = Segment>) -> Self {
        self.segments.extend(segments);
        self
    }

    pub fn build(self) -> Result<Line, ValidationError> {
        let voices = if self.voices.is_empty() {
            vec![VoiceId::default_id()]
        } else {
            self.voices
        };
        let line = Line {
            kind: self.kind,
            offset: self.offset,
            duration: self.duration,
            voices,
            segments: self.segments,
        };
        line.validate_local()?;
        Ok(line)
    }
}
