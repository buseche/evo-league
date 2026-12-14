//! Process-wide emblem dependencies held by `AppState`: the guarded fetcher, the cached index
//! and the pause between downloads.
use std::sync::Arc;
use std::time::Duration;

use super::fetch::{BoxFut, FetchError, Fetcher, ReqwestTransport, SafeFetcher};
use super::index::IndexCache;
use super::url::AllowedUrl;

/// Politeness toward a site that states no rate limit: one download at a time with a pause.
const DOWNLOAD_PAUSE: Duration = Duration::from_millis(250);

pub struct EmblemRuntime {
    pub fetcher: Arc<dyn Fetcher>,
    pub index: IndexCache,
    pub pause: Duration,
}

struct Unavailable;

impl Fetcher for Unavailable {
    fn get<'a>(&'a self, _: &'a AllowedUrl, _: usize) -> BoxFut<'a, Result<Vec<u8>, FetchError>> {
        Box::pin(async { Err(FetchError::Network) })
    }
}

impl EmblemRuntime {
    pub fn new(fetcher: Arc<dyn Fetcher>, pause: Duration) -> Self {
        Self {
            fetcher,
            index: IndexCache::new(),
            pause,
        }
    }

    /// Builds the real HTTP client lazily-safe: no request is made until an admin asks.
    pub fn production() -> Self {
        let fetcher: Arc<dyn Fetcher> = match ReqwestTransport::new() {
            Ok(t) => Arc::new(SafeFetcher::new(t)),
            Err(e) => {
                tracing::warn!(error = %e, "emblem HTTP client unavailable");
                Arc::new(Unavailable)
            }
        };
        Self::new(fetcher, DOWNLOAD_PAUSE)
    }
}
