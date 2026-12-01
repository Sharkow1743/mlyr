use std::sync::Arc;

use super::TrackQuery;

/// Optional query normalizer producing fallback query variants
pub trait QueryNormalizer: Send + Sync {
    fn normalize(&self, query: &TrackQuery) -> Vec<TrackQuery>;
}

/// Default no-op normalizer that returns no extra variants
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopNormalizer;

impl QueryNormalizer for NoopNormalizer {
    fn normalize(&self, _query: &TrackQuery) -> Vec<TrackQuery> {
        Vec::new()
    }
}

impl<N: QueryNormalizer + ?Sized> QueryNormalizer for &N {
    fn normalize(&self, query: &TrackQuery) -> Vec<TrackQuery> {
        (*self).normalize(query)
    }
}

impl<N: QueryNormalizer + ?Sized> QueryNormalizer for Box<N> {
    fn normalize(&self, query: &TrackQuery) -> Vec<TrackQuery> {
        (**self).normalize(query)
    }
}

impl<N: QueryNormalizer + ?Sized> QueryNormalizer for Arc<N> {
    fn normalize(&self, query: &TrackQuery) -> Vec<TrackQuery> {
        (**self).normalize(query)
    }
}

/// Builds an ordered, deduplicated query list where `queries[0]` is always `original`
pub fn build_query_list(
    original: &TrackQuery,
    normalizer: Option<&dyn QueryNormalizer>,
) -> Vec<TrackQuery> {
    let mut queries = vec![original.clone()];
    if let Some(norm) = normalizer {
        for variant in norm.normalize(original) {
            if !queries.iter().any(|existing| existing == &variant) {
                queries.push(variant);
            }
        }
    }
    queries
}
