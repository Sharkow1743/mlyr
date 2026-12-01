#[cfg(feature = "fetch-lrclib")]
pub mod lrclib;
#[cfg(feature = "fetch-musixmatch")]
pub mod musixmatch;
#[cfg(feature = "fetch-unison")]
pub mod unison;

#[cfg(feature = "fetch-lrclib")]
pub use lrclib::{KEY_LRCLIB_ID_STR, KEY_LRCLIB_ID_U64, LrclibProvider};
#[cfg(feature = "fetch-musixmatch")]
pub use musixmatch::{
    KEY_COMMONTRACK_ID, KEY_COMMONTRACK_ID_U64, KEY_MXM_TRACK_ID, KEY_MXM_TRACK_ID_U64,
    MusixmatchAuth, MusixmatchProvider,
};
#[cfg(feature = "fetch-unison")]
pub use unison::{
    KEY_APPLE_MUSIC_ID, KEY_SPOTIFY_ID, KEY_TIDAL_ID, KEY_UNISON_ISRC, KEY_YOUTUBE_ID,
    UnisonProvider,
};

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, SystemTime};

use reqwest::Response;
use reqwest::header::RETRY_AFTER;
use serde::de::DeserializeOwned;

use crate::builders::MlyrBuilder;
use crate::convert::{ConversionError, LyricsConverter};
use crate::model::Mlyr;

use super::pipeline::default_postprocess;
use super::{FetchContext, FetchError, RawCandidate, TrackQuery};

pub trait LyricsProvider: Send + Sync {
    type Format: LyricsConverter;

    fn id(&self) -> &str;

    fn fetch(
        &self,
        query: &TrackQuery,
        ctx: &FetchContext,
    ) -> impl Future<Output = Result<Vec<RawCandidate>, FetchError>> + Send;

    fn preprocess(&self, _raw: &mut RawCandidate) {}

    fn parse(&self, raw: &RawCandidate) -> Result<Mlyr, ConversionError> {
        Self::Format::to_mlyr(Self::Format::from(raw.payload.clone()))
    }

    fn postprocess(&self, builder: &mut MlyrBuilder, raw: &RawCandidate) {
        default_postprocess(self.id(), builder, raw);
    }
}

pub trait DynLyricsProvider: Send + Sync {
    fn id(&self) -> &str;

    fn fetch_dyn<'a>(
        &'a self,
        query: &'a TrackQuery,
        ctx: &'a FetchContext,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<RawCandidate>, FetchError>> + Send + 'a>>;

    fn preprocess(&self, raw: &mut RawCandidate);

    fn parse(&self, raw: &RawCandidate) -> Result<Mlyr, ConversionError>;

    fn postprocess(&self, builder: &mut MlyrBuilder, raw: &RawCandidate);
}

impl<P: LyricsProvider> DynLyricsProvider for P {
    fn id(&self) -> &str {
        LyricsProvider::id(self)
    }

    fn fetch_dyn<'a>(
        &'a self,
        query: &'a TrackQuery,
        ctx: &'a FetchContext,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<RawCandidate>, FetchError>> + Send + 'a>> {
        Box::pin(LyricsProvider::fetch(self, query, ctx))
    }

    fn preprocess(&self, raw: &mut RawCandidate) {
        LyricsProvider::preprocess(self, raw)
    }

    fn parse(&self, raw: &RawCandidate) -> Result<Mlyr, ConversionError> {
        LyricsProvider::parse(self, raw)
    }

    fn postprocess(&self, builder: &mut MlyrBuilder, raw: &RawCandidate) {
        LyricsProvider::postprocess(self, builder, raw)
    }
}

pub fn parse_retry_after(resp: &Response) -> Option<Duration> {
    let header_val = resp.headers().get(RETRY_AFTER)?.to_str().ok()?.trim();
    if let Ok(secs) = header_val.parse::<u64>() {
        return Some(Duration::from_secs(secs));
    }

    if let Ok(target) = http_date_to_system_time(header_val) {
        if let Ok(duration) = target.duration_since(SystemTime::now()) {
            return Some(duration);
        }
        return Some(Duration::ZERO);
    }
    None
}

pub fn http_date_to_system_time(s: &str) -> Result<SystemTime, ()> {
    let normalized: String = s
        .chars()
        .map(|c| if c == ',' || c == '-' { ' ' } else { c })
        .collect();
    let parts: Vec<&str> = normalized.split_whitespace().collect();
    if parts.len() < 4 {
        return Err(());
    }

    let mut day: Option<u64> = None;
    let mut month: Option<u64> = None;
    let mut year: Option<u64> = None;
    let mut time_str: Option<&str> = None;

    for part in parts {
        if time_str.is_none() && part.contains(':') && part.split(':').count() == 3 {
            time_str = Some(part);
        } else if month.is_none() && is_month_str(part) {
            month = Some(parse_month(part)?);
        } else if let Ok(num) = part.parse::<u64>() {
            if day.is_none() && (1..=31).contains(&num) {
                day = Some(num);
            } else if year.is_none() {
                year = Some(if num < 70 {
                    2000 + num
                } else if num < 100 {
                    1900 + num
                } else {
                    num
                });
            }
        }
    }

    let day = day.ok_or(())?;
    let month = month.ok_or(())?;
    let year = year.ok_or(())?;
    let time_str = time_str.ok_or(())?;

    let t_parts: Vec<&str> = time_str.split(':').collect();
    if t_parts.len() != 3 {
        return Err(());
    }
    let hour: u64 = t_parts[0].parse().map_err(|_| ())?;
    let min: u64 = t_parts[1].parse().map_err(|_| ())?;
    let sec: u64 = t_parts[2].parse().map_err(|_| ())?;

    if !(1970..=9999).contains(&year) || hour >= 24 || min >= 60 || sec >= 60 {
        return Err(());
    }

    let days_before_year = |y: u64| -> u64 {
        let y_prev = y - 1;
        y_prev * 365 + y_prev / 4 - y_prev / 100 + y_prev / 400
    };
    let mut total_days = days_before_year(year) - days_before_year(1970);

    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let mut days_in_months = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if is_leap {
        days_in_months[1] = 29;
    }

    for m in 0..(month - 1) as usize {
        total_days += days_in_months[m];
    }
    total_days += day - 1;

    let total_secs = total_days * 86_400 + hour * 3_600 + min * 60 + sec;
    Ok(SystemTime::UNIX_EPOCH + Duration::from_secs(total_secs))
}

fn is_month_str(s: &str) -> bool {
    matches!(
        s.to_ascii_lowercase().as_str(),
        "jan"
            | "feb"
            | "mar"
            | "apr"
            | "may"
            | "jun"
            | "jul"
            | "aug"
            | "sep"
            | "oct"
            | "nov"
            | "dec"
    )
}

fn parse_month(s: &str) -> Result<u64, ()> {
    match s.to_ascii_lowercase().as_str() {
        "jan" => Ok(1),
        "feb" => Ok(2),
        "mar" => Ok(3),
        "apr" => Ok(4),
        "may" => Ok(5),
        "jun" => Ok(6),
        "jul" => Ok(7),
        "aug" => Ok(8),
        "sep" => Ok(9),
        "oct" => Ok(10),
        "nov" => Ok(11),
        "dec" => Ok(12),
        _ => Err(()),
    }
}

pub(super) async fn read_error_body(resp: Response) -> String {
    match resp.bytes().await {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => String::new(),
    }
}

pub(super) async fn read_json_response<T: DeserializeOwned>(
    resp: Response,
    label: &str,
) -> Result<T, FetchError> {
    let status = resp.status();
    let bytes = resp.bytes().await?;
    serde_json::from_slice(&bytes).map_err(|e| FetchError::InvalidResponse {
        status: Some(status.as_u16()),
        message: format!("Failed to decode {label}: {e}"),
    })
}
