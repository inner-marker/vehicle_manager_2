//! Rate limits on the whole API (phaseplan-6.md 4f; sub-plan 04 §5.1; decision #071): a small
//! limiter of our own, one token bucket per key, kept in memory.
//!
//! - **Every `/api/` request:** [`GENERAL`] (300 a minute, in bursts of up to 100), counted
//!   **per account** once signed in (so a desktop's sync, however many requests, is one
//!   person's) and **per client** before that.
//! - **Sign-in and the other secrets** ([`STRICT_PATHS`]: signing in, setup and its code,
//!   recovery, entering a mode, the Admin-mode PIN): also [`STRICT`] (10 a minute) per client.
//!
//! Over a limit, the answer is **429** with `Retry-After` (seconds) and
//! [`ApiError::TooManyRequests`]. Pages and assets aren't counted. The middleware sits inside
//! the auth layer, which has already found who is signed in (a request refused there costs
//! nothing). Wrong passwords and codes are limited separately, and lastingly
//! (`crate::login_limiter`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Request, State};
use axum::http::HeaderValue;
use axum::http::header::RETRY_AFTER;
use axum::middleware::{self, Next};
use axum::response::Response;
use domain::api::ApiError;
use domain::log_area;
use domain::time::Clock;

use crate::sessions::SignedIn;

/// A rate: so many requests a minute, in bursts of up to so many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    /// Requests a minute, on average.
    pub per_minute: u32,
    /// The most at once (the bucket's size).
    pub burst: u32,
}

/// Every API request: 300 a minute, bursts of 100.
pub const GENERAL: Rate = Rate {
    per_minute: 300,
    burst: 100,
};

/// Sign-in and the other secrets: 10 a minute.
pub const STRICT: Rate = Rate {
    per_minute: 10,
    burst: 10,
};

/// The paths [`STRICT`] also applies to.
pub const STRICT_PATHS: &[&str] = &[
    "/api/v1/sign-in",
    "/api/v1/setup",
    "/api/v1/setup/code",
    "/api/v1/rebuild/begin",
    "/api/v1/recovery/request",
    "/api/v1/recovery/complete",
    "/api/v1/recovery/reset",
    "/api/v1/mode",
    "/api/v1/me/admin-pin/set",
];

/// Above this many keys, full buckets (keys quiet long enough to have refilled) are dropped.
const MOST_KEYS: usize = 10_000;

/// One key's bucket.
#[derive(Debug, Clone, Copy)]
struct Bucket {
    /// Requests it may still make (fractions refill over time).
    tokens: f64,
    /// When it was last refilled, in Unix milliseconds.
    updated: i64,
}

/// The token buckets.
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, Bucket>>,
    clock: Arc<dyn Clock + Send + Sync>,
}

impl std::fmt::Debug for RateLimiter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RateLimiter")
            .finish_non_exhaustive()
    }
}

impl RateLimiter {
    /// A limiter with every bucket full, timed by `clock`.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock + Send + Sync>) -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
            clock,
        }
    }

    /// Takes one request from `key`'s bucket at `rate`.
    ///
    /// # Errors
    ///
    /// How many milliseconds until it may, if the bucket is empty.
    pub fn take(&self, key: &str, rate: Rate) -> Result<(), i64> {
        let now = self.clock.now().as_millis();
        let per_milli = f64::from(rate.per_minute) / 60_000.0;
        let burst = f64::from(rate.burst);
        let mut buckets = self
            .buckets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if buckets.len() > MOST_KEYS {
            buckets.retain(|_, bucket| {
                #[expect(clippy::cast_precision_loss, reason = "milliseconds, far below 2^52")]
                let refilled = bucket.tokens + (now - bucket.updated) as f64 * per_milli;
                refilled < burst
            });
        }
        let bucket = buckets.entry(key.to_owned()).or_insert(Bucket {
            tokens: burst,
            updated: now,
        });
        #[expect(clippy::cast_precision_loss, reason = "milliseconds, far below 2^52")]
        let elapsed = (now - bucket.updated).max(0) as f64;
        bucket.tokens = (bucket.tokens + elapsed * per_milli).min(burst);
        bucket.updated = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            Ok(())
        } else {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "under a minute, in milliseconds"
            )]
            let wait = ((1.0 - bucket.tokens) / per_milli).ceil() as i64;
            Err(wait.max(1))
        }
    }
}

/// Puts the rate limits on `router` (inside the auth layer: apply it first).
pub fn apply<S>(router: Router<S>, limiter: Arc<RateLimiter>) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    router.layer(middleware::from_fn_with_state(limiter, limit))
}

/// The client a request came from, as the sign-in limiter names it.
fn client_of(request: &Request) -> String {
    let forwarded: Vec<&str> = request
        .headers()
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();
    let joined = forwarded.join(",");
    crate::client_address::client_from_forwarded(
        (!forwarded.is_empty()).then_some(joined.as_str()),
        crate::client_address::proxy_hops(),
    )
}

async fn limit(State(limiter): State<Arc<RateLimiter>>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    if !path.starts_with("/api/") {
        return next.run(request).await;
    }
    let client = client_of(&request);
    let general_key = request.extensions().get::<SignedIn>().map_or_else(
        || format!("client:{client}"),
        |signed_in| format!("account:{}", signed_in.user),
    );
    let strict = STRICT_PATHS.contains(&path);
    let refused = limiter.take(&general_key, GENERAL).err().or_else(|| {
        strict
            .then(|| limiter.take(&format!("strict:{client}"), STRICT).err())
            .flatten()
    });
    match refused {
        None => next.run(request).await,
        Some(wait_millis) => {
            tracing::info!(target: log_area::AUTH, path, client, key = general_key, strict, "request refused: rate limit");
            let mut response = crate::auth::refusal_response(ApiError::TooManyRequests);
            let seconds = (wait_millis + 999) / 1000;
            if let Ok(value) = HeaderValue::from_str(&seconds.to_string()) {
                response.headers_mut().insert(RETRY_AFTER, value);
            }
            response
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::StatusCode;
    use axum::routing::get;
    use domain::test_support::ManualClock;
    use domain::time::UnixMillis;
    use tower::ServiceExt;

    use super::*;

    const NOW: UnixMillis = UnixMillis::from_millis(1_700_000_000_000);

    #[test]
    fn a_burst_then_the_steady_rate() {
        let clock = Arc::new(ManualClock::new(NOW));
        let limiter = RateLimiter::new(Arc::clone(&clock) as Arc<dyn Clock + Send + Sync>);
        for _ in 0..100 {
            assert_eq!(limiter.take("client:a", GENERAL), Ok(()));
        }
        // 300 a minute: one more every 200 ms.
        assert_eq!(limiter.take("client:a", GENERAL), Err(200));
        assert_eq!(limiter.take("client:b", GENERAL), Ok(()), "its own bucket");
        clock.advance(200);
        assert_eq!(limiter.take("client:a", GENERAL), Ok(()));
        assert!(limiter.take("client:a", GENERAL).is_err());
        // A quiet minute fills it again, never past the burst.
        clock.advance(60_000);
        for _ in 0..100 {
            assert_eq!(limiter.take("client:a", GENERAL), Ok(()));
        }
        assert!(limiter.take("client:a", GENERAL).is_err());
    }

    async fn status_and_wait(
        router: &Router,
        path: &str,
        client: &str,
    ) -> (StatusCode, Option<String>) {
        let response = router
            .clone()
            .oneshot(
                Request::get(path)
                    .header("x-forwarded-for", client)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let wait = response
            .headers()
            .get(RETRY_AFTER)
            .map(|value| value.to_str().unwrap().to_owned());
        (response.status(), wait)
    }

    #[tokio::test]
    async fn sign_in_is_limited_to_10_a_minute_per_client_and_pages_not_at_all() {
        let clock = Arc::new(ManualClock::new(NOW));
        let limiter = Arc::new(RateLimiter::new(
            Arc::clone(&clock) as Arc<dyn Clock + Send + Sync>
        ));
        let router = apply(
            Router::new()
                .route("/api/v1/sign-in", get(|| async { "ok" }))
                .route("/api/v1/handshake", get(|| async { "ok" }))
                .route("/", get(|| async { "page" })),
            limiter,
        );
        for _ in 0..10 {
            assert_eq!(
                status_and_wait(&router, "/api/v1/sign-in", "203.0.113.7")
                    .await
                    .0,
                StatusCode::OK
            );
        }
        assert_eq!(
            status_and_wait(&router, "/api/v1/sign-in", "203.0.113.7").await,
            (StatusCode::TOO_MANY_REQUESTS, Some("6".to_owned())),
            "10 a minute: one more every 6 seconds"
        );
        assert_eq!(
            status_and_wait(&router, "/api/v1/sign-in", "198.51.100.2")
                .await
                .0,
            StatusCode::OK,
            "another client"
        );
        assert_eq!(
            status_and_wait(&router, "/api/v1/handshake", "203.0.113.7")
                .await
                .0,
            StatusCode::OK,
            "other API paths have the general limit only"
        );
        for _ in 0..200 {
            assert_eq!(
                status_and_wait(&router, "/", "203.0.113.7").await.0,
                StatusCode::OK
            );
        }
        clock.advance(6_000);
        assert_eq!(
            status_and_wait(&router, "/api/v1/sign-in", "203.0.113.7")
                .await
                .0,
            StatusCode::OK,
            "free again"
        );
    }
}
