use std::sync::Arc;

use anyhow::Result;
use axum::Router;
use axum::routing::get;
use axum_prometheus::{EndpointLabel, PrometheusMetricLayerBuilder};
use log::info;

use nederlandskie_core::config::Config;
use nederlandskie_core::services::{Bluesky, Database};

use super::admin;
use super::endpoints::{describe_feed_generator, did_json, get_feed_skeleton, root};
use super::feeds::Feeds;
use super::state::FeedServerState;

pub struct FeedServer {
    database: Arc<Database>,
    config: Arc<Config>,
    feeds: Arc<Feeds>,
    bluesky: Arc<Bluesky>,
}

impl FeedServer {
    pub fn new(
        database: Arc<Database>,
        config: Arc<Config>,
        feeds: Arc<Feeds>,
        bluesky: Arc<Bluesky>,
    ) -> Self {
        Self {
            database,
            config,
            feeds,
            bluesky,
        }
    }

    pub async fn serve(self) -> Result<()> {
        let state = FeedServerState {
            database: self.database,
            config: self.config.clone(),
            feeds: self.feeds,
            bluesky: self.bluesky,
        };

        let mut router = Router::new()
            .route("/", get(root))
            .route("/.well-known/did.json", get(did_json))
            .route(
                "/xrpc/app.bsky.feed.describeFeedGenerator",
                get(describe_feed_generator),
            )
            .route(
                "/xrpc/app.bsky.feed.getFeedSkeleton",
                get(get_feed_skeleton),
            );

        if self.config.admin_credentials.is_some() {
            info!("Admin interface is enabled at /admin");
            router = router.nest("/admin", admin::router(state.clone()));
        } else {
            info!(
                "Admin interface is disabled, set ADMIN_USERNAME and ADMIN_PASSWORD to enable it"
            );
        }

        let mut app = router.with_state(state);

        if self.config.metrics_enabled {
            let (prometheus_layer, metrics_handle) = PrometheusMetricLayerBuilder::new()
                .with_endpoint_label_type(EndpointLabel::MatchedPathWithFallbackFn(|_| {
                    "<unmatched>".to_owned()
                }))
                .with_ignore_pattern("<unmatched>")
                .with_default_metrics()
                .build_pair();
            app = app
                .route(
                    "/metrics",
                    get(move || async move { metrics_handle.render() }),
                )
                .layer(prometheus_layer);
        }

        let addr = "0.0.0.0:3030";
        info!("Serving feed on {}", addr);

        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, app).await?;
        Ok(())
    }
}
