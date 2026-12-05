//! The `chalkbook` command line.

use std::{net::SocketAddr, path::PathBuf};

use anyhow::Context as _;
use clap::{Args, Parser, Subcommand};
use domain::clock::Clock;
use tokio::net::TcpListener;
use topcoat::asset::AssetBundle;

#[derive(Parser)]
#[command(name = "chalkbook", about = "Chalkbook, a training log")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create or migrate the database, then serve the app.
    Serve(ServeArgs),
}

#[derive(Args)]
struct ServeArgs {
    /// Address to listen on.
    #[arg(long, env = "HOST", default_value = "127.0.0.1")]
    host: String,
    /// Port to listen on; 0 picks a free one.
    #[arg(long, env = "PORT", default_value_t = 3000)]
    port: u16,
    /// The SQLite database file. Created if missing. There's deliberately no
    /// default, so a misconfigured deploy can't quietly start with an empty
    /// database somewhere off the volume.
    #[arg(long, env = "DATABASE_PATH")]
    database_path: PathBuf,
    /// Freeze the clock at this instant, in milliseconds since the Unix epoch,
    /// so every request sees the same "now". For screenshots and fixtures.
    #[cfg(feature = "test-support")]
    #[arg(long, value_name = "UNIX_MILLIS")]
    frozen_clock: Option<i64>,
}

impl ServeArgs {
    #[cfg(feature = "test-support")]
    fn clock(&self) -> Clock {
        self.frozen_clock.map_or(Clock::System, |millis| {
            Clock::Frozen(domain::model::Instant::from_unix_millis(millis))
        })
    }

    #[cfg(not(feature = "test-support"))]
    #[expect(
        clippy::unused_self,
        reason = "only test-support builds read a frozen clock from the arguments"
    )]
    fn clock(&self) -> Clock {
        Clock::System
    }
}

/// Parses the command line and runs it.
pub async fn run() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Serve(args) => serve(args).await,
    }
}

async fn serve(args: ServeArgs) -> anyhow::Result<()> {
    let assets = AssetBundle::load().context(
        "no asset bundle next to the chalkbook binary: build it with `cargo xtask e2e`, \
         or run `topcoat asset bundle --bin chalkbook` after `cargo build`",
    )?;
    let pool = open_database(&args.database_path).await?;

    let listener = TcpListener::bind((args.host.as_str(), args.port))
        .await
        .with_context(|| format!("couldn't listen on {}:{}", args.host, args.port))?;
    let addr: SocketAddr = listener.local_addr()?;
    tracing::info!("listening on http://{addr}");

    topcoat::serve(listener, crate::router(pool.clone(), args.clock(), assets)).await?;
    // Closing runs `PRAGMA optimize` on each connection.
    pool.close().await;
    Ok(())
}

/// Opens the database at `path`, creating it if missing, and applies pending
/// migrations. Runs before the server listens.
pub async fn open_database(path: &std::path::Path) -> anyhow::Result<db::Pool> {
    let pool = db::connect(path)
        .await
        .with_context(|| format!("couldn't open the database at {}", path.display()))?;
    db::migrate(&pool)
        .await
        .context("couldn't apply database migrations")?;
    Ok(pool)
}
