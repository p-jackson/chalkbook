//! The `chalkbook` command line: serving the app, and the admin commands run
//! over `fly ssh console`.

use std::{
    io::Write as _,
    net::SocketAddr,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use clap::{Args, Parser, Subcommand};
use domain::{
    clock::{self, Clock},
    invite::{INVITE_LIFETIME, InviteCode},
};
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
    /// Invite codes, the only way to sign up.
    #[command(subcommand)]
    Invite(InviteCommand),
    /// Seed states for tests and agents. Only in `test-support` builds.
    #[cfg(feature = "test-support")]
    #[command(subcommand)]
    Fixtures(FixturesCommand),
}

#[derive(Subcommand)]
enum InviteCommand {
    /// Create single-use invite codes that last 14 days, and print each with
    /// its sign-up link.
    Create {
        /// How many to create.
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u16).range(1..=100))]
        count: u16,
        /// The SQLite database file. Created and migrated if missing.
        #[arg(long, env = "DATABASE_PATH")]
        database_path: PathBuf,
    },
}

#[cfg(feature = "test-support")]
#[derive(Subcommand)]
enum FixturesCommand {
    /// Load a named fixture under a new user, and print its handle as JSON:
    /// ids, the user's email and password, and anything else a test needs.
    Load {
        /// The fixture: one of `chalkbook fixtures list`.
        name: String,
        /// The SQLite database file to load it into. A running server can be
        /// using it.
        #[arg(long)]
        db: PathBuf,
        /// The user to create, whose email is `<user>@example.test`. Must be
        /// new to this database.
        #[arg(long)]
        user: String,
    },
    /// List the named fixtures.
    List,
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
        Command::Invite(InviteCommand::Create {
            count,
            database_path,
        }) => create_invites(&database_path, count).await,
        #[cfg(feature = "test-support")]
        Command::Fixtures(FixturesCommand::Load { name, db, user }) => {
            load_fixture(&name, &db, &user).await
        }
        #[cfg(feature = "test-support")]
        Command::Fixtures(FixturesCommand::List) => list_fixtures(),
    }
}

/// Creates `count` invites and prints a line for each: the code and its
/// sign-up link, as a path to put after the site's address.
async fn create_invites(database_path: &Path, count: u16) -> anyhow::Result<()> {
    let pool = open_database(database_path).await?;
    let now = Clock::System.now();
    let expires_at = clock::after(now, INVITE_LIFETIME);
    let mut codes = Vec::with_capacity(usize::from(count));
    let mut tx = db::write_tx(&pool).await?;
    for _ in 0..count {
        let mut bytes = [0; 5];
        getrandom::fill(&mut bytes)
            .map_err(|error| anyhow::anyhow!("no randomness for a code: {error}"))?;
        let code = InviteCode::from_bytes(bytes);
        db::invites::create(&mut tx, &code.hash(), now, expires_at).await?;
        codes.push(code);
    }
    tx.commit().await?;
    pool.close().await;

    let mut out = std::io::stdout().lock();
    for code in codes {
        writeln!(out, "{code}  {}", signup_link(&code))?;
    }
    Ok(())
}

/// `/signup?invite=CODE`, the sign-up page with the code filled in. Written
/// out because `href!` needs a request; a test checks it's the right page.
pub fn signup_link(code: &InviteCode) -> String {
    format!("/signup?invite={code}")
}

#[cfg(feature = "test-support")]
async fn load_fixture(name: &str, database_path: &Path, user: &str) -> anyhow::Result<()> {
    let available = || {
        fixtures::ALL
            .iter()
            .map(|named| named.name)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let named = fixtures::find(name)
        .with_context(|| format!("no fixture named `{name}`; there are: {}", available()))?;
    let pool = open_database(database_path).await?;
    let handle = (named.build)(fixtures::NOW, user).load(&pool).await?;
    pool.close().await;
    writeln!(
        std::io::stdout().lock(),
        "{}",
        serde_json::to_string(&handle)?
    )?;
    Ok(())
}

#[cfg(feature = "test-support")]
fn list_fixtures() -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    for named in fixtures::ALL {
        writeln!(out, "{:<10} {}", named.name, named.description)?;
    }
    Ok(())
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
pub async fn open_database(path: &Path) -> anyhow::Result<db::Pool> {
    let pool = db::connect(path)
        .await
        .with_context(|| format!("couldn't open the database at {}", path.display()))?;
    db::migrate(&pool)
        .await
        .context("couldn't apply database migrations")?;
    Ok(pool)
}
