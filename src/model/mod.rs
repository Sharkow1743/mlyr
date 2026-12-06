mod line;
mod lyrics;
mod metadata;
mod segment;
mod source;
mod sync_kind;
mod voice;

pub use line::{Line, LineKind};
pub use lyrics::Lyrics;
pub use metadata::Metadata;
pub use segment::Segment;
pub use source::Source;
pub use sync_kind::SyncKind;
pub use voice::{AgentKind, Singer, Voice, VoiceId, VoiceRole};

use std::time::Duration;

use crate::fetch::{Scorer, ScorerExtensions, TrackQuery};
use crate::{MlyrBuilder, SignedTimestamp};

#[derive(Debug, PartialEq, Clone, Default)]
pub struct Mlyr {
    pub(crate) metadata: Metadata,
    pub(crate) lyrics: Lyrics,
}

impl Mlyr {
    pub fn metadata(&self) -> Option<&Metadata> {
        if self.metadata.is_empty() {
            None
        } else {
            Some(&self.metadata)
        }
    }

    pub fn metadata_ref(&self) -> &Metadata {
        &self.metadata
    }

    pub fn lyrics(&self) -> &Lyrics {
        &self.lyrics
    }

    pub fn lines(&self) -> &[Line] {
        &self.lyrics.lines
    }

    pub fn into_builder(self) -> MlyrBuilder {
        MlyrBuilder::from_mlyr(self)
    }

    pub fn sync_kind(&self) -> SyncKind {
        if self.lyrics.lines.is_empty() {
            return SyncKind::None;
        }

        let mut has_subline_sync = false;
        let mut total_scored_segs = 0usize;
        let mut single_char_segs = 0usize;
        let mut total_boundaries = 0usize;
        let mut intra_word_splits = 0usize;

        for line in &self.lyrics.lines {
            let active: Vec<&Segment> = line
                .segments
                .iter()
                .filter(|s| !s.text.trim().is_empty())
                .collect();

            if active.len() <= 1 {
                continue;
            }

            let first_offset = active[0].offset;
            if !active[1..].iter().any(|s| s.offset > first_offset) {
                continue;
            }

            has_subline_sync = true;

            for seg in &active {
                let alnum_len = seg.text.chars().filter(|c| c.is_alphanumeric()).count();
                if alnum_len > 0 {
                    total_scored_segs += 1;
                    if alnum_len == 1 {
                        single_char_segs += 1;
                    }
                }
            }

            for pair in active.windows(2) {
                total_boundaries += 1;
                if let (Some(prev_last), Some(curr_first)) =
                    (pair[0].text.chars().last(), pair[1].text.chars().next())
                {
                    if prev_last.is_alphanumeric()
                        && curr_first.is_alphanumeric()
                        && !is_cjk_char(prev_last)
                        && !is_cjk_char(curr_first)
                    {
                        intra_word_splits += 1;
                    }
                }
            }
        }

        if !has_subline_sync {
            return SyncKind::Line;
        }

        if total_scored_segs > 0 && single_char_segs * 100 >= total_scored_segs * 95 {
            return SyncKind::Character;
        }

        if (intra_word_splits >= 1 && total_boundaries <= 20) || intra_word_splits >= 2 {
            return SyncKind::Syllable;
        }

        SyncKind::Word
    }

    pub fn score<S: Scorer + ?Sized>(&self, query: &TrackQuery, scorer: &S) -> f32 {
        scorer.score(
            std::slice::from_ref(query),
            self,
            None,
            &ScorerExtensions::new(),
        )
    }

    pub fn score_with<S: Scorer + ?Sized>(
        &self,
        queries: &[TrackQuery],
        scorer: &S,
        provider_id: Option<&str>,
        extensions: &ScorerExtensions,
    ) -> f32 {
        scorer.score(queries, self, provider_id, extensions)
    }

    /// Shifts all lyric line offsets, preserving relative spacing
    /// Shifts are clamped to make sure line offsets don't become negative. Increases `metadata.length`, if needed
    /// Returns clamped offset
    pub fn shift(&mut self, offset: impl Into<SignedTimestamp>) -> Duration {
        let offset = offset.into();
        if self.lyrics.lines.is_empty() || offset.magnitude.is_zero() {
            return Duration::ZERO;
        }

        if offset.negative {
            let min_offset = self
                .lyrics
                .lines
                .iter()
                .map(|l| l.offset)
                .min()
                .unwrap_or(Duration::ZERO);
            let effective = offset.magnitude.min(min_offset);
            for line in &mut self.lyrics.lines {
                line.offset -= effective;
            }
            effective
        } else {
            let mut max_end = Duration::ZERO;
            for line in &mut self.lyrics.lines {
                line.offset = line.offset.saturating_add(offset.magnitude);
                max_end = max_end.max(line.offset.saturating_add(line.duration));
            }
            if let Some(ref mut track_length) = self.metadata.length {
                *track_length = (*track_length).max(max_end);
            }
            offset.magnitude
        }
    }

    pub fn default_voice(&self) -> VoiceId {
        self.metadata.default_voice()
    }
}

fn is_cjk_char(c: char) -> bool {
    matches!(
        c as u32,
        0x1100..=0x11FF   // Hangul Jamo
        | 0x3040..=0x309F // Hiragana
        | 0x30A0..=0x30FF // Katakana
        | 0x3130..=0x318F // Hangul Compatibility Jamo
        | 0x31F0..=0x31FF // Katakana Phonetic Extensions
        | 0x3400..=0x4DBF // CJK Unified Ideographs Extension A
        | 0x4E00..=0x9FFF // CJK Unified Ideographs
        | 0xAC00..=0xD7AF // Hangul Syllables
        | 0xF900..=0xFAFF // CJK Compatibility Ideographs
    )
}
