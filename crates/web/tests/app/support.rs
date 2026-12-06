//! In-process test harness: the real router over a fresh, migrated database,
//! driven with `Router::handle`. No server, no browser.

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

use domain::{clock::Clock, model::Instant};
use scraper::{Html, Selector};
use tempfile::TempDir;
use topcoat::{
    asset::AssetBundle,
    cookie::Cookie,
    router::{Body, Router, StatusCode, request::Request, to_bytes},
};

/// 2026-01-05T09:00:00Z, a Monday: the fixtures' "now".
pub(crate) const NOW: Instant = fixtures::NOW;

pub(crate) const HOUR_MILLIS: i64 = 60 * 60 * 1000;
pub(crate) const DAY_MILLIS: i64 = 24 * HOUR_MILLIS;

/// `NOW` moved by `millis`.
pub(crate) fn now_plus(millis: i64) -> Instant {
    Instant::from_unix_millis(NOW.unix_millis() + millis)
}

pub(crate) struct TestApp {
    /// Rebuilt by [`TestApp::set_now`] to move the clock.
    router: Mutex<Router>,
    pub(crate) pool: db::Pool,
    _dir: TempDir,
}

pub(crate) struct TestResponse {
    pub(crate) status: StatusCode,
    pub(crate) content_type: Option<String>,
    pub(crate) location: Option<String>,
    pub(crate) set_cookies: Vec<String>,
    pub(crate) body: String,
}

impl TestResponse {
    pub(crate) fn html(&self) -> Html {
        Html::parse_document(&self.body)
    }

    /// The text of the first element matching `selector`, trimmed.
    pub(crate) fn text(&self, selector: &str) -> Option<String> {
        let html = self.html();
        let found = html.select(&select(selector)).next()?;
        Some(found.text().collect::<String>().trim().to_owned())
    }

    /// The `value` of the first element matching `selector`.
    pub(crate) fn value(&self, selector: &str) -> Option<String> {
        let html = self.html();
        let found = html.select(&select(selector)).next()?;
        found.attr("value").map(str::to_owned)
    }
}

pub(crate) fn select(selector: &str) -> Selector {
    Selector::parse(selector).unwrap()
}

impl TestApp {
    pub(crate) async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = web::cli::open_database(&dir.path().join("test.db"))
            .await
            .unwrap();
        let router = web::router(pool.clone(), Clock::Frozen(NOW), assets());
        Self {
            router: Mutex::new(router),
            pool,
            _dir: dir,
        }
    }

    /// Freezes the clock at `now` for later requests. The database stays.
    pub(crate) fn set_now(&self, now: Instant) {
        *self.router.lock().unwrap() = web::router(self.pool.clone(), Clock::Frozen(now), assets());
    }

    /// Loads the named fixture under a new user called `user`.
    pub(crate) async fn load(&self, fixture: &str, user: &str) -> fixtures::Handle {
        let named = fixtures::find(fixture).unwrap();
        (named.build)(NOW, user).load(&self.pool).await.unwrap()
    }

    /// A browser with no cookies yet.
    pub(crate) fn client(&self) -> TestClient<'_> {
        TestClient {
            app: self,
            cookies: Mutex::default(),
        }
    }

    /// A cookie-less GET.
    pub(crate) async fn get(&self, path: &str) -> TestResponse {
        self.client().get(path).await
    }

    async fn handle(&self, request: Request) -> TestResponse {
        let router = self.router.lock().unwrap().clone();
        let response = router.handle(request).await;
        let status = response.status();
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .map(|value| value.to_str().unwrap().to_owned())
        };
        let content_type = header("content-type");
        let location = header("location");
        let set_cookies = response
            .headers()
            .get_all("set-cookie")
            .iter()
            .map(|value| value.to_str().unwrap().to_owned())
            .collect();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        TestResponse {
            status,
            content_type,
            location,
            set_cookies,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
}

/// A browser: it keeps the cookies responses set and sends them back. It
/// doesn't follow redirects.
pub(crate) struct TestClient<'a> {
    app: &'a TestApp,
    cookies: Mutex<BTreeMap<String, String>>,
}

impl<'a> TestClient<'a> {
    /// A browser logged in as the fixture's user, through the real login form.
    pub(crate) async fn logged_in(app: &'a TestApp, handle: &fixtures::Handle) -> Self {
        let client = app.client();
        let response = client
            .post_form(
                "/login",
                &[
                    ("email", &handle.user.email),
                    ("password", handle.user.password),
                ],
            )
            .await;
        assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
        client
    }

    /// Another browser holding this one's cookies as they are now.
    pub(crate) fn copy(&self) -> Self {
        Self {
            app: self.app,
            cookies: Mutex::new(self.cookies.lock().unwrap().clone()),
        }
    }

    pub(crate) async fn get(&self, path: &str) -> TestResponse {
        self.send("GET", path, &[], Body::empty()).await
    }

    /// POSTs `fields` as a form, the way a browser submits one.
    pub(crate) async fn post_form(&self, path: &str, fields: &[(&str, &str)]) -> TestResponse {
        self.post_form_with(path, fields, &[]).await
    }

    /// [`post_form`](Self::post_form) with extra request headers.
    pub(crate) async fn post_form_with(
        &self,
        path: &str,
        fields: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> TestResponse {
        let body = fields
            .iter()
            .map(|(name, value)| format!("{}={}", form_encode(name), form_encode(value)))
            .collect::<Vec<_>>()
            .join("&");
        let mut headers = headers.to_vec();
        headers.push(("content-type", "application/x-www-form-urlencoded"));
        self.send("POST", path, &headers, Body::from(body)).await
    }

    /// Sends a request carrying this browser's cookies, and keeps the cookies
    /// the response sets.
    pub(crate) async fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Body,
    ) -> TestResponse {
        let cookies = self
            .cookies
            .lock()
            .unwrap()
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        let mut builder = Request::builder().method(method).uri(path);
        if !cookies.is_empty() {
            builder = builder.header("cookie", cookies);
        }
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        let request = builder.body(body).unwrap();
        let response = self.app.handle(request).await;
        let mut cookies = self.cookies.lock().unwrap();
        for header in &response.set_cookies {
            let cookie = Cookie::parse(header.clone()).unwrap();
            let removed = cookie.value().is_empty()
                || cookie
                    .max_age()
                    .is_some_and(|age| age.is_zero() || age.is_negative());
            if removed {
                cookies.remove(cookie.name());
            } else {
                cookies.insert(cookie.name().to_owned(), cookie.value().to_owned());
            }
        }
        response
    }
}

/// `application/x-www-form-urlencoded` encoding of one name or value.
fn form_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'*' => {
                char::from(byte).to_string()
            }
            b' ' => "+".to_owned(),
            other => format!("%{other:02X}"),
        })
        .collect()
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
