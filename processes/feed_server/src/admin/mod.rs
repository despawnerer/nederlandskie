//! Admin interface, mounted at `/admin` when admin credentials are configured.
//!
//! Every route in here sits behind HTTP basic auth and a cross-site request
//! guard, so new sections only need to be added to `router()` (and linked from
//! the nav in `templates/admin/layout.html`) to be protected.

mod dashboard;
mod profiles;

use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;

use nederlandskie_core::config::Config;

use crate::state::FeedServerState;

pub fn router(state: FeedServerState) -> Router<FeedServerState> {
    Router::new()
        .route("/", get(dashboard::dashboard))
        .route("/profiles", get(profiles::search))
        .route("/profiles/country", post(profiles::set_country))
        // Layers run bottom to top, so authentication happens first
        .layer(middleware::from_fn(reject_cross_site_requests))
        .layer(middleware::from_fn_with_state(state, require_basic_auth))
}

async fn require_basic_auth(
    State(config): State<Arc<Config>>,
    request: Request,
    next: Next,
) -> Response {
    let Some((username, password)) = &config.admin_credentials else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let expected = format!("{username}:{password}");

    match basic_auth_credentials(request.headers()) {
        Some(provided) if constant_time_eq(provided.as_bytes(), expected.as_bytes()) => {
            next.run(request).await
        }
        _ => (
            StatusCode::UNAUTHORIZED,
            [(
                header::WWW_AUTHENTICATE,
                r#"Basic realm="nederlandskie admin", charset="UTF-8""#,
            )],
            "Unauthorized",
        )
            .into_response(),
    }
}

/// Browsers attach basic auth credentials to cross-site requests too, so
/// anything that changes state must come from our own pages.
async fn reject_cross_site_requests(request: Request, next: Next) -> Response {
    let is_safe_method = matches!(*request.method(), Method::GET | Method::HEAD);

    let is_cross_site = request
        .headers()
        .get("sec-fetch-site")
        .is_some_and(|value| value != "same-origin" && value != "none");

    if !is_safe_method && is_cross_site {
        return (StatusCode::FORBIDDEN, "Cross-site requests are not allowed").into_response();
    }

    next.run(request).await
}

/// Returns the decoded `username:password` from the Authorization header.
fn basic_auth_credentials(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, encoded) = value.split_once(' ')?;

    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }

    String::from_utf8(BASE64.decode(encoded.trim()).ok()?).ok()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}
