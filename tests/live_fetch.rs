#![cfg(all(
    feature = "fetch",
    feature = "fetch-lrclib",
    feature = "fetch-musixmatch",
    feature = "fetch-unison",
    feature = "lrc",
    feature = "ttml",
    feature = "richsync"
))]

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use mlyr::fetch::{
    DynLyricsProvider, FetchContext, Key, LrclibProvider, LyricsProvider, MusixmatchProvider,
    ScoredCandidate, Scorer, ScorerExtensions, TrackQuery, UnisonProvider, fetch_stream,
    run_provider,
};
use mlyr::format::inline_text::format_qiml_inline_text;
use mlyr::format::timestamp::{format_position, format_short_duration};

fn live_context() -> FetchContext {
    FetchContext::new()
        .with_user_agent("mlyr-live-test/0.4.0 (https://github.com/example/mlyr)")
        .with_timeout(Duration::from_secs(15))
}

fn sample_query() -> TrackQuery {
    TrackQuery::new("Never Gonna Give You Up", "Rick Astley")
        .album("Whenever You Need Somebody")
        .duration(Duration::from_secs(213))
}

fn print_candidate(hit: &ScoredCandidate) {
    println!(
        "\n=== [{}] score={:.2} sync={:?} lines={} source={:?} ===",
        hit.provider_id,
        hit.score,
        hit.mlyr.sync_kind(),
        hit.mlyr.lyrics().lines.len(),
        hit.source_url
    );
    if let Some(meta) = hit.mlyr.metadata() {
        println!(
            "meta: title={:?} artist={:?} album={:?} length={:?}",
            meta.title, meta.artist, meta.album, meta.length
        );
        for src in &meta.sources {
            println!(
                "source: type={:?} name={:?} content={:?}",
                src.kind, src.name, src.content
            );
        }
    }
    for line in &hit.mlyr.lyrics().lines {
        let tag = if line.is_bg() { "bg" } else { "line" };
        let ts = format_position(line.offset);
        let dur = format_short_duration(line.duration);
        let (text, footer) = format_qiml_inline_text(&line.segments);
        let footer_str = footer.map(|f| format!(" @ {f}")).unwrap_or_default();
        let voices_str: Vec<&str> = line.voices.iter().map(|v| v.as_str()).collect();
        println!(
            "  [{ts} +{dur}] ({tag} {}) {text}{footer_str}",
            voices_str.join(" ")
        );
    }
}

#[tokio::test]
#[ignore = "hits live LRCLIB API"]
async fn live_lrclib() {
    let provider = LrclibProvider::new();
    let ctx = live_context();
    let query = sample_query();
    let exts = ScorerExtensions::new();

    let hits = run_provider(&provider, &query, &ctx, None, None, &exts, 1.0)
        .await
        .expect("LRCLIB request failed");

    assert!(!hits.is_empty(), "expected at least one LRCLIB candidate");
    for hit in &hits {
        hit.mlyr.validate().expect("candidate must be valid Mlyr");
        print_candidate(hit);
    }
}

#[tokio::test]
#[ignore = "hits live Unison API"]
async fn live_unison() {
    let provider = UnisonProvider::new();
    let ctx = live_context();
    let query = TrackQuery::new("Explorer", "Justice, Connan Mockasin")
        .album("Hyperdrama")
        .with_extension(Key::new("youtube_id"), "Ugr4KKK_SqY".to_string());
    let exts = ScorerExtensions::new();

    let hits = run_provider(&provider, &query, &ctx, None, None, &exts, 1.0)
        .await
        .expect("Unison request failed");

    assert!(!hits.is_empty(), "expected at least one Unison candidate");
    for hit in &hits {
        hit.mlyr.validate().expect("candidate must be valid Mlyr");
        print_candidate(hit);
    }
}

#[tokio::test]
#[ignore = "hits live Musixmatch internal API"]
async fn live_musixmatch_internal() {
    let provider = MusixmatchProvider::new();
    let ctx = live_context();
    let query = sample_query();
    let exts = ScorerExtensions::new();

    let hits = run_provider(&provider, &query, &ctx, None, None, &exts, 1.0)
        .await
        .expect("Musixmatch request failed");

    if hits.is_empty() {
        let raw = provider.fetch(&query, &ctx).await.unwrap();
        eprintln!("raw candidates from Musixmatch: {}", raw.len());
        for (i, r) in raw.iter().enumerate() {
            let parsed = LyricsProvider::parse(&provider, r);
            eprintln!(
                "  [{i}] hint={:?} parse={:?} meta={:?}",
                r.format_hint,
                parsed.as_ref().err(),
                r.fetched_meta
            );
            if let Ok(mlyr) = parsed {
                let mut builder = mlyr.into_builder();
                LyricsProvider::postprocess(&provider, &mut builder, r);
                eprintln!("  [{i}] build={:?}", builder.build().err());
            }
        }
    }

    assert!(
        !hits.is_empty(),
        "expected at least one Musixmatch candidate"
    );
    for hit in &hits {
        hit.mlyr.validate().expect("candidate must be valid Mlyr");
        print_candidate(hit);
    }
}

struct PreferWordSyncScorer;

impl Scorer for PreferWordSyncScorer {
    fn score(
        &self,
        queries: &[TrackQuery],
        mlyr: &mlyr::Mlyr,
        _provider_id: Option<&str>,
        _extensions: &ScorerExtensions,
    ) -> f32 {
        if let (Some(q_dur), Some(m_len)) =
            (queries[0].duration, mlyr.metadata().and_then(|m| m.length))
        {
            if q_dur.abs_diff(m_len) > Duration::from_secs(15) {
                return 0.0;
            }
        }
        match mlyr.sync_kind() {
            mlyr::SyncKind::Word => 1.0,
            mlyr::SyncKind::Line => 0.7,
            _ => 0.0,
        }
    }
}

#[tokio::test]
#[ignore = "hits all live providers concurrently"]
async fn live_fetch_stream_all() {
    let providers: Vec<Arc<dyn DynLyricsProvider>> = vec![
        Arc::new(LrclibProvider::new()),
        Arc::new(UnisonProvider::new()),
        Arc::new(MusixmatchProvider::new()),
    ];

    let query = sample_query();
    let ctx = live_context();
    let exts = ScorerExtensions::new();

    let mut stream = fetch_stream(
        providers,
        &query,
        &ctx,
        None,
        Some(&PreferWordSyncScorer),
        &exts,
        1.0,
    );

    let mut any_ok = false;
    while let Some((provider_id, result)) = stream.next().await {
        match result {
            Ok(candidates) => {
                println!(
                    "\n[{provider_id}] returned {} valid candidates",
                    candidates.len()
                );
                for c in &candidates {
                    c.mlyr.validate().unwrap();
                    print_candidate(c);
                }
                if !candidates.is_empty() {
                    any_ok = true;
                }
            }
            Err(err) => {
                eprintln!("\n[{provider_id}] error: {err}");
            }
        }
    }

    assert!(any_ok, "expected at least one provider to succeed");
}
