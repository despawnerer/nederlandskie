extern crate nederlandskie_feed_server;

use std::sync::Arc;

use anyhow::Result;
use env_logger::Env;
use log::info;

use nederlandskie_core::config::Config;
use nederlandskie_core::services::{Bluesky, Database};
use nederlandskie_feed_server::{FeedServer, feeds::initialize_all_feeds};

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();

    info!("Loading configuration");

    let config = Arc::new(Config::load()?);

    info!("Connecting to the database");

    let database = Arc::new(Database::connect(&config.database_url).await?);

    info!("Initializing feeds");

    let feeds = Arc::new(initialize_all_feeds());

    let bluesky = Arc::new(Bluesky::unauthenticated());

    let feed_server = FeedServer::new(database, config, feeds, bluesky);

    info!("Starting Feed Server");

    feed_server.serve().await
}
