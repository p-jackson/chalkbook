//! In-process test harness: the real router over a fresh, migrated database,
//! driven with `Router::handle`. No server, no browser.

use std::{path::PathBuf, sync::OnceLock};

use domain::{clock::Clock, model::Instant};
use scraper::Html;
use tempfile::TempDir;
use topcoat::{
    asset::AssetBundle,
    router::{Body, Router, StatusCode, request::Request, to_bytes},
};

/// 2026-01-05T09:00:00Z, a Monday.
pub(crate) const NOW: Instant = Instant::from_unix_millis(1_767_603_600_000);

pub(crate) struct TestApp {
    router: Router,
    pub(crate) pool: db::Pool,
    _dir: TempDir,
}

pub(crate) struct TestResponse {
    pub(crate) status: StatusCode,
    pub(crate) content_type: Option<String>,
    pub(crate) body: String,
}

impl TestResponse {
    pub(crate) fn html(&self) -> Html {
        Html::parse_document(&self.body)
    }
}

impl TestApp {
    pub(crate) async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = web::cli::open_database(&dir.path().join("test.db"))
            .await
            .unwrap();
        let router = web::router(pool.clone(), Clock::Frozen(NOW), assets());
        Self {
            router,
            pool,
            _dir: dir,
        }
    }

    pub(crate) async fn get(&self, path: &str) -> TestResponse {
        let request = Request::<()>::get(path).body(Body::empty()).unwrap();
        let response = self.router.handle(request).await;
        let status = response.status();
        let content_type = response
            .headers()
            .get("content-type")
            .map(|value| value.to_str().unwrap().to_owned());
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        TestResponse {
            status,
            content_type,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
}

/// The asset bundle for this test binary, built once per process the same way
/// `topcoat asset bundle` builds one for the real binary: by scanning the
/// executable for `asset!` declarations.
fn assets() -> AssetBundle {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    let dir = DIR.get_or_init(|| {
        let exe = std::env::current_exe().unwrap();
        let dir = exe.with_extension("assets");
        let binary = std::fs::read(&exe).unwrap();
        let config = topcoat_asset::BundlerConfig::new().cache_dir(dir.join("cache"));
        topcoat_asset::Bundler::new(&config)
            .bundle(&binary, &dir)
            .unwrap();
        dir
    });
    AssetBundle::load_dir(dir).unwrap()
}
