//! HTTP fetching behind traits. `SafeFetcher` owns the policy (allowlist on every hop, redirect
//! limit, size cap); the `Transport` underneath does one raw request, so tests script it.
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use reqwest::redirect::Policy;

use super::url::AllowedUrl;

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

const MAX_REDIRECTS: usize = 3;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(20);
/// Identifies the importer so the site operator can see who is crawling and why.
const USER_AGENT: &str =
    "evo-next-emblem-importer/0.1 (admin-triggered, low volume; credit: football-logos.cc)";

#[derive(Debug, PartialEq, Eq)]
pub enum FetchError {
    /// A redirect (or input) pointed outside the allowlist.
    Blocked,
    TooManyRedirects,
    Status(u16),
    TooLarge,
    Network,
}

pub struct RawResponse {
    pub status: u16,
    pub location: Option<String>,
    pub body: Vec<u8>,
}

/// One request, redirects NOT followed. Implementations stop reading beyond `max_bytes`.
pub trait Transport: Send + Sync {
    fn send<'a>(
        &'a self,
        url: &'a AllowedUrl,
        max_bytes: usize,
    ) -> BoxFut<'a, Result<RawResponse, FetchError>>;
}

/// What the rest of the app depends on: a guarded GET returning the (capped) body.
pub trait Fetcher: Send + Sync {
    fn get<'a>(
        &'a self,
        url: &'a AllowedUrl,
        max_bytes: usize,
    ) -> BoxFut<'a, Result<Vec<u8>, FetchError>>;
}

pub struct SafeFetcher<T: Transport> {
    transport: T,
}

impl<T: Transport> SafeFetcher<T> {
    pub fn new(transport: T) -> Self {
        Self { transport }
    }

    async fn follow(&self, start: &AllowedUrl, max_bytes: usize) -> Result<Vec<u8>, FetchError> {
        let mut current = start.clone();
        for _ in 0..=MAX_REDIRECTS {
            let res = self.transport.send(&current, max_bytes).await?;
            match res.status {
                200 => {
                    // Checked again here so a transport that over-reads can never leak through.
                    if res.body.len() > max_bytes {
                        return Err(FetchError::TooLarge);
                    }
                    return Ok(res.body);
                }
                301 | 302 | 303 | 307 | 308 => {
                    let location = res.location.ok_or(FetchError::Status(res.status))?;
                    current = current.join(&location).map_err(|_| FetchError::Blocked)?;
                }
                other => return Err(FetchError::Status(other)),
            }
        }
        Err(FetchError::TooManyRedirects)
    }
}

impl<T: Transport> Fetcher for SafeFetcher<T> {
    fn get<'a>(
        &'a self,
        url: &'a AllowedUrl,
        max_bytes: usize,
    ) -> BoxFut<'a, Result<Vec<u8>, FetchError>> {
        Box::pin(self.follow(url, max_bytes))
    }
}

/// Production transport. Redirects are off so `SafeFetcher` can vet every hop.
pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    pub fn new() -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(TOTAL_TIMEOUT)
            .redirect(Policy::none())
            .user_agent(USER_AGENT)
            .https_only(true)
            .build()?;
        Ok(Self { client })
    }

    async fn request(&self, url: &AllowedUrl, max_bytes: usize) -> Result<RawResponse, FetchError> {
        let mut res = self.client.get(url.as_str()).send().await.map_err(|e| {
            tracing::warn!(error = %e, "emblem source request failed");
            FetchError::Network
        })?;
        let status = res.status().as_u16();
        let location = res
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        if res.content_length().is_some_and(|n| n > max_bytes as u64) {
            return Err(FetchError::TooLarge);
        }
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|e| {
            tracing::warn!(error = %e, "emblem source body failed");
            FetchError::Network
        })? {
            if body.len() + chunk.len() > max_bytes {
                return Err(FetchError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(RawResponse {
            status,
            location,
            body,
        })
    }
}

impl Transport for ReqwestTransport {
    fn send<'a>(
        &'a self,
        url: &'a AllowedUrl,
        max_bytes: usize,
    ) -> BoxFut<'a, Result<RawResponse, FetchError>> {
        Box::pin(self.request(url, max_bytes))
    }
}

#[cfg(test)]
pub mod test_support {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    type Canned = (u16, Option<String>, Vec<u8>);

    /// Scripted transport: url -> response; records every requested URL.
    #[derive(Default)]
    pub struct StubTransport {
        pub routes: Mutex<HashMap<String, Canned>>,
        pub calls: Mutex<Vec<String>>,
    }

    impl StubTransport {
        pub fn ok(self, url: &str, body: &[u8]) -> Self {
            self.routes
                .lock()
                .unwrap()
                .insert(url.into(), (200, None, body.to_vec()));
            self
        }
        pub fn redirect(self, url: &str, to: &str) -> Self {
            self.routes
                .lock()
                .unwrap()
                .insert(url.into(), (302, Some(to.into()), vec![]));
            self
        }
    }

    impl SafeFetcher<StubTransport> {
        pub fn calls(&self) -> usize {
            self.transport.calls.lock().unwrap().len()
        }
    }

    impl Transport for StubTransport {
        fn send<'a>(
            &'a self,
            url: &'a AllowedUrl,
            _max: usize,
        ) -> BoxFut<'a, Result<RawResponse, FetchError>> {
            self.calls.lock().unwrap().push(url.as_str().to_string());
            let found = self.routes.lock().unwrap().get(url.as_str()).cloned();
            Box::pin(async move {
                let (status, location, body) = found.unwrap_or((404, None, vec![]));
                Ok(RawResponse {
                    status,
                    location,
                    body,
                })
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::StubTransport;
    use super::*;

    fn u(s: &str) -> AllowedUrl {
        AllowedUrl::parse(s).unwrap()
    }

    const A: &str = "https://assets.football-logos.cc/logos/x/700x700/a.1.png";

    #[tokio::test]
    async fn returns_the_body_on_200() {
        let f = SafeFetcher::new(StubTransport::default().ok(A, b"hello"));
        assert_eq!(f.get(&u(A), 100).await.unwrap(), b"hello");
    }

    #[tokio::test]
    async fn follows_redirects_inside_the_allowlist() {
        let t = StubTransport::default()
            .redirect(A, "/logos/x/700x700/b.2.png")
            .ok(
                "https://assets.football-logos.cc/logos/x/700x700/b.2.png",
                b"ok",
            );
        let f = SafeFetcher::new(t);
        assert_eq!(f.get(&u(A), 100).await.unwrap(), b"ok");
    }

    #[tokio::test]
    async fn blocks_redirects_off_the_allowlist_without_requesting_them() {
        for target in [
            "https://evil.com/x.png",
            "http://assets.football-logos.cc/x.png",
            "https://169.254.169.254/latest/meta-data",
            "https://football-logos.cc.evil.com/x",
        ] {
            let f = SafeFetcher::new(StubTransport::default().redirect(A, target));
            assert_eq!(
                f.get(&u(A), 100).await,
                Err(FetchError::Blocked),
                "{target}"
            );
            assert_eq!(f.transport.calls.lock().unwrap().len(), 1);
        }
    }

    #[tokio::test]
    async fn stops_redirect_loops() {
        let f = SafeFetcher::new(StubTransport::default().redirect(A, A));
        assert_eq!(f.get(&u(A), 100).await, Err(FetchError::TooManyRedirects));
    }

    #[tokio::test]
    async fn rejects_oversized_bodies_and_error_statuses() {
        let f = SafeFetcher::new(StubTransport::default().ok(A, &[0u8; 101]));
        assert_eq!(f.get(&u(A), 100).await, Err(FetchError::TooLarge));
        assert_eq!(
            f.get(&u("https://football-logos.cc/missing/"), 100).await,
            Err(FetchError::Status(404))
        );
    }
}
