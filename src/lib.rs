pub mod builders;
#[cfg(feature = "convert")]
pub mod convert;
#[cfg(feature = "embedding")]
pub mod embedding;
pub mod fetch;
pub mod format;
pub mod model;
pub mod validation;

pub use builders::{IntoOffset, LineBuilder, MlyrBuilder};
#[cfg(feature = "lrc")]
pub use convert::Lrc;
#[cfg(feature = "lyricsfile")]
pub use convert::Lyricsfile;
#[cfg(feature = "richsync")]
pub use convert::Richsync;
#[cfg(feature = "ttml")]
pub use convert::Ttml;
#[cfg(feature = "convert")]
pub use convert::{ConversionError, LyricsConverter};
#[cfg(feature = "lyricify")]
pub use convert::{LyricifyLines, LyricifyQuickExport, LyricifySyllable};
#[cfg(feature = "embedding")]
pub use embedding::EmbeddingError;
pub use fetch::{
    DefaultScorer, KEY_ISRC, Key, NoopNormalizer, ProviderExtensions, QueryNormalizer,
    ScoredCandidate, Scorer, ScorerExtensions, TrackQuery,
};
#[cfg(feature = "fetch")]
pub use fetch::{
    DynLyricsProvider, FetchContext, FetchError, LyricsProvider, fetch_stream, run_provider,
};
#[cfg(feature = "fetch-unison")]
pub use fetch::{
    KEY_APPLE_MUSIC_ID, KEY_SPOTIFY_ID, KEY_TIDAL_ID, KEY_UNISON_ISRC, KEY_YOUTUBE_ID,
    UnisonProvider,
};
#[cfg(feature = "fetch-musixmatch")]
pub use fetch::{
    KEY_COMMONTRACK_ID, KEY_COMMONTRACK_ID_U64, KEY_MXM_TRACK_ID, KEY_MXM_TRACK_ID_U64,
    MusixmatchAuth, MusixmatchProvider,
};
#[cfg(feature = "fetch-lrclib")]
pub use fetch::{KEY_LRCLIB_ID_STR, KEY_LRCLIB_ID_U64, LrclibProvider};
#[cfg(feature = "qiml")]
pub use format::MlyrQiml;
pub use format::{FormatError, SignedTimestamp};
pub use model::{
    AgentKind, Line, LineKind, Lyrics, Metadata, Mlyr, Segment, Singer, Source, SyncKind, Voice,
    VoiceId, VoiceRole,
};
pub use validation::ValidationError;
