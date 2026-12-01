#![cfg(feature = "fetch")]

use std::time::Duration;

use mlyr::MlyrBuilder;
use mlyr::fetch::QueryNormalizer;
use mlyr::fetch::default_postprocess;
use mlyr::fetch::extensions::{Key, ProviderExtensions};
use mlyr::fetch::normalize::build_query_list;
use mlyr::fetch::providers::http_date_to_system_time;
use mlyr::fetch::types::{FetchedMetadata, KEY_ISRC, RawCandidate, TrackQuery};

#[test]
fn test_key_type_isolation() {
    const ID_U64: Key<u64> = Key::new("rick_id");
    const ID_STR: Key<String> = Key::new("rick_id");

    let p_ext = ProviderExtensions::new()
        .with(ID_U64, 1987)
        .with(ID_STR, "never_gonna_give_you_up".to_string());

    assert_eq!(p_ext.get(ID_U64), Some(&1987));
    assert_eq!(
        p_ext.get(ID_STR).map(String::as_str),
        Some("never_gonna_give_you_up")
    );
}

#[test]
fn test_provider_extensions_equality() {
    const KEY_A: Key<String> = Key::new("artist_key");
    let ext1 = ProviderExtensions::new().with(KEY_A, "Rick Astley".to_string());
    let ext2 = ProviderExtensions::new().with(KEY_A, "Rick Astley".to_string());
    let ext3 = ProviderExtensions::new().with(KEY_A, "Different Artist".to_string());

    assert_eq!(ext1, ext2);
    assert_ne!(ext1, ext3);
}

#[test]
fn test_track_query_equality_and_deduplication() {
    let q1 = TrackQuery::new("Never Gonna Give You Up", "Rick Astley")
        .album("Whenever You Need Somebody")
        .with_extension(KEY_ISRC, "GBARL8700014".to_string());
    let q2 = TrackQuery::new("Never Gonna Give You Up", "Rick Astley")
        .album("Whenever You Need Somebody")
        .with_extension(KEY_ISRC, "GBARL8700014".to_string());
    let q3 = TrackQuery::new("Never Gonna Give You Up", "Rick Astley");

    assert_eq!(q1, q2);
    assert_ne!(q1, q3);

    struct DupNormalizer;
    impl QueryNormalizer for DupNormalizer {
        fn normalize(&self, query: &TrackQuery) -> Vec<TrackQuery> {
            vec![query.clone(), query.clone()]
        }
    }

    let deduped = build_query_list(&q1, Some(&DupNormalizer));
    assert_eq!(deduped.len(), 1);
}

#[test]
fn test_default_postprocess_preserves_valid_duration() {
    let mut builder = MlyrBuilder::new();
    let raw = RawCandidate::new("").with_fetched_meta(FetchedMetadata {
        title: Some("Never Gonna Give You Up".into()),
        artist: Some("Rick Astley".into()),
        album: Some("Whenever You Need Somebody".into()),
        length: Some(Duration::from_secs(213)),
        sources: Vec::new(),
    });

    default_postprocess("rick_provider", &mut builder, &raw);

    let mlyr = builder.build().unwrap();
    assert_eq!(
        mlyr.metadata().unwrap().length,
        Some(Duration::from_secs(213))
    );
    assert_eq!(
        mlyr.metadata().unwrap().title.as_deref(),
        Some("Never Gonna Give You Up")
    );
    assert!(
        mlyr.metadata()
            .unwrap()
            .sources
            .iter()
            .any(|s| s.kind == "provider")
    );
}

#[test]
fn test_http_date_parsing() {
    let t1 = http_date_to_system_time("Sun, 06 Nov 1994 08:49:37 GMT").unwrap();
    let t2 = http_date_to_system_time("Sunday, 06-Nov-94 08:49:37 GMT").unwrap();
    let t3 = http_date_to_system_time("Sun Nov 6 08:49:37 1994").unwrap();

    assert_eq!(t1, t2);
    assert_eq!(t1, t3);
}
