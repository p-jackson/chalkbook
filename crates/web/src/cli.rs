use std::{
    io::{self, IsTerminal as _, Write as _},
    net::SocketAddr,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use clap::{Args, Parser, Subcommand};
use domain::{
    account::Email,
    clock::{self, Clock},
    invite::{INVITE_LIFETIME, InviteCode},
    model::{SessionId, UserId},
};
use tokio::net::TcpListener;
use topcoat::asset::AssetBundle;

use crate::auth;

#[derive(Parser)]
#[command(name = "chalkbook", about = "Chalkbook, a training log")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Create or migrate the database, then serve the app")]
    Serve(ServeArgs),
    #[command(subcommand, about = "Invite codes, the only way to sign up")]
    Invite(InviteCommand),
    #[command(subcommand, about = "Reset a user's password, or delete them")]
    User(UserCommand),
    #[command(subcommand, about = "Bring back a deleted Session")]
    Session(SessionCommand),
    #[cfg(feature = "test-support")]
    #[command(
        subcommand,
        about = "Seed states for tests and agents. Only in `test-support` builds"
    )]
    Fixtures(FixturesCommand),
}

#[derive(Subcommand)]
enum InviteCommand {
    #[command(
        about = "Create single-use invite codes that last 14 days, and print each with its sign-up link"
    )]
    Create {
        #[arg(
            long,
            default_value_t = 1,
            value_parser = clap::value_parser!(u16).range(1..=100),
            help = "How many to create"
        )]
        count: u16,
        #[command(flatten)]
        database: ExistingDatabase,
    },
}

#[derive(Subcommand)]
enum UserCommand {
    #[command(
        about = "Set a user's password and log them out everywhere. Prompts for the password, or reads a line from stdin when that isn't a terminal"
    )]
    SetPassword {
        #[arg(help = "The email they signed up with")]
        email: String,
        #[command(flatten)]
        database: ExistingDatabase,
    },
    #[command(about = "Delete a user and everything they own. Doesn't ask first")]
    Delete {
        #[arg(help = "The email they signed up with")]
        email: String,
        #[command(flatten)]
        database: ExistingDatabase,
    },
}

#[derive(Subcommand)]
enum SessionCommand {
    #[command(
        about = "Restore a Session its user deleted in the last 30 days. Refused if it's unfinished and they have another unfinished Session"
    )]
    Restore {
        #[arg(help = "The Session's id, from its `/sessions/<id>` URL")]
        id: i64,
        #[command(flatten)]
        database: ExistingDatabase,
    },
}

#[derive(Args)]
struct ExistingDatabase {
    #[arg(
        long,
        env = "DATABASE_PATH",
        help = "The SQLite database file. Migrated if behind; never created"
    )]
    database_path: PathBuf,
}

impl ExistingDatabase {
    async fn open(&self) -> anyhow::Result<db::Pool> {
        open_database(&self.database_path, db::IfMissing::Fail).await
    }
}

#[cfg(feature = "test-support")]
#[derive(Subcommand)]
enum FixturesCommand {
    #[command(
        about = "Load a named fixture under a new user, and print its handle as JSON: ids, the user's email and password, and anything else a test needs"
    )]
    Load {
        #[arg(help = "The fixture: one of `chalkbook fixtures list`")]
        name: String,
        #[arg(
            long,
            help = "The SQLite database file to load it into. A running server can be using it"
        )]
        db: PathBuf,
        #[arg(
            long,
            help = "The user to create, whose email is `<user>@example.test`. Must be new to this database"
        )]
        user: String,
    },
    #[command(
        about = "Create an unused invite without a user, and print its code and sign-up path as JSON. It's dated from the fixtures' fixed \"now\", so it's for servers with that `--frozen-clock`"
    )]
    Invite {
        #[arg(
            long,
            help = "The SQLite database file to create it in. A running server can be using it"
        )]
        db: PathBuf,
    },
    #[command(about = "List the named fixtures")]
    List,
}

#[derive(Args)]
struct ServeArgs {
    #[arg(
        long,
        env = "HOST",
        default_value = "127.0.0.1",
        help = "Address to listen on"
    )]
    host: String,
    #[arg(
        long,
        env = "PORT",
        default_value_t = 3000,
        help = "Port to listen on; 0 picks a free one"
    )]
    port: u16,
    #[arg(
        long,
        env = "DATABASE_PATH",
        help = "The SQLite database file. There's deliberately no default, so a misconfigured deploy can't quietly start with an empty database somewhere off the volume"
    )]
    database_path: PathBuf,
    #[arg(
        long,
        env = "CHALKBOOK_INIT_DB",
        value_parser = clap::builder::FalseyValueParser::new(),
        help = "Create the database if it's missing. Without this a missing database stops the boot: in production it means the restore from the replica didn't happen. Only for the very first deploy, and locally. CHALKBOOK_INIT_DB=1 turns it on; 0, false or empty leave it off"
    )]
    init_db: bool,
    #[cfg(feature = "test-support")]
    #[arg(
        long,
        value_name = "UNIX_MILLIS",
        help = "Freeze the clock at this instant, in milliseconds since the Unix epoch, so every request sees the same \"now\" until `POST /_clock` with `now=UNIX_MILLIS` moves it. For screenshots and fixtures"
    )]
    frozen_clock: Option<i64>,
}

impl ServeArgs {
    #[cfg(feature = "test-support")]
    fn clock(&self) -> Clock {
        self.frozen_clock.map_or(Clock::System, |millis| {
            Clock::Frozen(clock::FrozenClock::at(
                domain::model::Instant::from_unix_millis(millis),
            ))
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
        Command::Invite(InviteCommand::Create { count, database }) => {
            create_invites(&database, count).await
        }
        Command::User(UserCommand::SetPassword { email, database }) => {
            set_password(&database, &email).await
        }
        Command::User(UserCommand::Delete { email, database }) => {
            delete_user(&database, &email).await
        }
        Command::Session(SessionCommand::Restore { id, database }) => {
            restore_session(&database, SessionId::new(id)).await
        }
        #[cfg(feature = "test-support")]
        Command::Fixtures(FixturesCommand::Load { name, db, user }) => {
            load_fixture(&name, &db, &user).await
        }
        #[cfg(feature = "test-support")]
        Command::Fixtures(FixturesCommand::Invite { db }) => create_fixture_invite(&db).await,
        #[cfg(feature = "test-support")]
        Command::Fixtures(FixturesCommand::List) => list_fixtures(),
    }
}

async fn set_password(database: &ExistingDatabase, email: &str) -> anyhow::Result<()> {
    let pool = database.open().await?;
    let (user, email) = find_user(&pool, email).await?;
    let password = read_new_password(&email)?;
    if let Some(error) = auth::new_password_error(&password) {
        anyhow::bail!(error);
    }
    let password_hash = auth::hash_password(password)
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let mut tx = db::write_tx(&pool).await?;
    let changed = db::users::set_password(&mut tx, user, &password_hash).await?;
    anyhow::ensure!(changed, "{email} was deleted in the meantime");
    db::logins::delete_all(&mut tx, user).await?;
    tx.commit().await?;
    pool.close().await;
    writeln!(
        io::stdout().lock(),
        "Changed the password of {email} and logged them out everywhere"
    )?;
    Ok(())
}

async fn delete_user(database: &ExistingDatabase, email: &str) -> anyhow::Result<()> {
    let pool = database.open().await?;
    let (user, email) = find_user(&pool, email).await?;
    let mut tx = db::write_tx(&pool).await?;
    db::users::delete(&mut tx, user).await?;
    tx.commit().await?;
    pool.close().await;
    writeln!(
        io::stdout().lock(),
        "Deleted {email} and everything they owned"
    )?;
    Ok(())
}

async fn restore_session(database: &ExistingDatabase, session: SessionId) -> anyhow::Result<()> {
    let pool = database.open().await?;
    let id = session.get();
    let user = db::sessions::deleted_owner(&pool, session)
        .await?
        .with_context(|| {
            format!("there's no deleted Session {id}: it was never deleted, or was purged")
        })?;
    let email = db::users::email(&pool, user).await?.unwrap_or_default();
    let mut tx = db::write_tx(&pool).await?;
    let restored = db::sessions::restore(&mut tx, user, session).await?;
    tx.commit().await?;
    pool.close().await;
    match restored {
        db::sessions::Restored::Restored => {
            writeln!(io::stdout().lock(), "Restored Session {id} of {email}")?;
            Ok(())
        }
        db::sessions::Restored::AlreadyUnfinished(other) => anyhow::bail!(
            "Session {id} is unfinished, and {email} already has the unfinished Session {}: \
             they must finish or delete that one first",
            other.get()
        ),
        db::sessions::Restored::NotDeleted => {
            anyhow::bail!("Session {id} was restored or purged in the meantime")
        }
    }
}

async fn find_user(pool: &db::Pool, email: &str) -> anyhow::Result<(UserId, Email)> {
    let email =
        Email::parse(email).map_err(|_| anyhow::anyhow!("`{email}` isn't an email address"))?;
    let found = db::users::credentials(pool, &email)
        .await?
        .with_context(|| format!("there's no user with the email {email}"))?;
    Ok((found.user, email))
}

fn read_new_password(email: &Email) -> anyhow::Result<String> {
    if io::stdin().is_terminal() {
        let password = rpassword::prompt_password(format!("New password for {email}: "))?;
        let again = rpassword::prompt_password("Again: ")?;
        anyhow::ensure!(password == again, "the passwords don't match");
        return Ok(password);
    }
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

async fn create_invites(database: &ExistingDatabase, count: u16) -> anyhow::Result<()> {
    let pool = database.open().await?;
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

    let mut out = io::stdout().lock();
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
    let pool = open_database(database_path, db::IfMissing::Create).await?;
    let handle = (named.build)(fixtures::NOW, user).load(&pool).await?;
    pool.close().await;
    writeln!(io::stdout().lock(), "{}", serde_json::to_string(&handle)?)?;
    Ok(())
}

#[cfg(feature = "test-support")]
async fn create_fixture_invite(database_path: &Path) -> anyhow::Result<()> {
    let pool = open_database(database_path, db::IfMissing::Create).await?;
    let code = fixtures::unused_invite(&pool, fixtures::NOW).await?;
    pool.close().await;
    writeln!(
        io::stdout().lock(),
        "{}",
        serde_json::json!({ "invite": code.as_str(), "signup": signup_link(&code) })
    )?;
    Ok(())
}

#[cfg(feature = "test-support")]
fn list_fixtures() -> anyhow::Result<()> {
    let mut out = io::stdout().lock();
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
    let if_missing = if args.init_db {
        db::IfMissing::Create
    } else {
        db::IfMissing::Fail
    };
    let pool = open_database(&args.database_path, if_missing).await?;

    let listener = TcpListener::bind((args.host.as_str(), args.port))
        .await
        .with_context(|| format!("couldn't listen on {}:{}", args.host, args.port))?;
    let addr: SocketAddr = listener.local_addr()?;
    tracing::info!("listening on http://{addr}");

    let clock = args.clock();
    let purging = tokio::spawn(crate::purge::every_day(pool.clone(), clock.clone()));
    topcoat::serve(listener, crate::router(pool.clone(), clock, assets)).await?;
    purging.abort();
    pool.close().await;
    Ok(())
}

/// Opens the database at `path`, creating it only if `if_missing` says so, and
/// applies pending migrations, first copying the database into `pre-migrate/`
/// next to it when they'd change existing data. Runs before the server listens.
pub async fn open_database(path: &Path, if_missing: db::IfMissing) -> anyhow::Result<db::Pool> {
    let pool = db::connect(path, if_missing).await.with_context(|| {
        let hint = match if_missing {
            db::IfMissing::Create => "",
            db::IfMissing::Fail => {
                ". If this is a brand-new deployment, start `chalkbook serve` once with \
                 CHALKBOOK_INIT_DB=1 (or --init-db) to create it; otherwise restore it \
                 (docs/runbook.md)"
            }
        };
        format!("couldn't open the database at {}{hint}", path.display())
    })?;
    if let Some(copy) =
        crate::pre_migrate::copy_if_pending(&pool, path, Clock::System.now()).await?
    {
        tracing::info!(
            "migrations are pending: copied the database to {}",
            copy.display()
        );
    }
    db::migrate(&pool)
        .await
        .context("couldn't apply database migrations")?;
    Ok(pool)
}
