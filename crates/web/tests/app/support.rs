use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

use domain::{
    clock::{Clock, FrozenClock},
    model::Instant,
};
use scraper::{Html, Selector};
use tempfile::TempDir;
use topcoat::{
    asset::AssetBundle,
    cookie::Cookie,
    router::{Body, Router, StatusCode, request::Request, to_bytes},
};

pub(crate) const NOW: Instant = fixtures::NOW;

pub(crate) const HOUR_MILLIS: i64 = 60 * 60 * 1000;
pub(crate) const DAY_MILLIS: i64 = 24 * HOUR_MILLIS;

pub(crate) fn now_plus(millis: i64) -> Instant {
    Instant::from_unix_millis(NOW.unix_millis() + millis)
}

pub(crate) struct TestApp {
    router: Router,
    clock: FrozenClock,
    pub(crate) pool: db::Pool,
    dir: TempDir,
}

pub(crate) struct TestResponse {
    pub(crate) status: StatusCode,
    pub(crate) content_type: Option<String>,
    pub(crate) location: Option<String>,
    pub(crate) cache_control: Option<String>,
    pub(crate) set_cookies: Vec<String>,
    pub(crate) body: String,
    pub(crate) bytes: Vec<u8>,
}

impl TestResponse {
    pub(crate) fn html(&self) -> Html {
        Html::parse_document(&self.body)
    }

    pub(crate) fn text(&self, selector: &str) -> Option<String> {
        let html = self.html();
        let found = html.select(&select(selector)).next()?;
        Some(found.text().collect::<String>().trim().to_owned())
    }

    pub(crate) fn value(&self, selector: &str) -> Option<String> {
        let html = self.html();
        let found = html.select(&select(selector)).next()?;
        found.attr("value").map(str::to_owned)
    }
}

pub(crate) fn select(selector: &str) -> Selector {
    Selector::parse(selector).unwrap()
}

pub(crate) fn field_error(response: &TestResponse, name: &str) -> Option<String> {
    let html = response.html();
    let input = html
        .select(&select(&format!("input[name={name}]")))
        .next()?;
    let described_by = input.attr("aria-describedby")?;
    described_by.split(' ').find_map(|id| {
        let element = html
            .select(&select(&format!(r#"[id="{id}"][data-slot=field-error]"#)))
            .next()?;
        Some(element.text().collect::<String>())
    })
}

impl TestApp {
    pub(crate) async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = web::cli::open_database(&dir.path().join("test.db"), db::IfMissing::Create)
            .await
            .unwrap();
        let clock = FrozenClock::at(NOW);
        let router = web::router(pool.clone(), Clock::Frozen(clock.clone()), assets());
        Self {
            router,
            clock,
            pool,
            dir,
        }
    }

    pub(crate) fn set_now(&self, now: Instant) {
        self.clock.set(now);
    }

    pub(crate) fn database_path(&self) -> PathBuf {
        self.dir.path().join("test.db")
    }

    pub(crate) async fn load(&self, fixture: &str, user: &str) -> fixtures::Handle {
        let named = fixtures::find(fixture).unwrap();
        (named.build)(NOW, user).load(&self.pool).await.unwrap()
    }

    pub(crate) fn client(&self) -> TestClient<'_> {
        TestClient {
            app: self,
            cookies: Mutex::default(),
        }
    }

    pub(crate) async fn get(&self, path: &str) -> TestResponse {
        self.client().get(path).await
    }

    async fn handle(&self, request: Request) -> TestResponse {
        let response = self.router.handle(request).await;
        let status = response.status();
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .map(|value| value.to_str().unwrap().to_owned())
        };
        let content_type = header("content-type");
        let location = header("location");
        let cache_control = header("cache-control");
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
            cache_control,
            set_cookies,
            body: String::from_utf8_lossy(&bytes).into_owned(),
            bytes: bytes.to_vec(),
        }
    }
}

pub(crate) struct TestClient<'a> {
    app: &'a TestApp,
    cookies: Mutex<BTreeMap<String, String>>,
}

impl<'a> TestClient<'a> {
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

    pub(crate) fn set_cookie(&self, name: &str, value: &str) {
        self.cookies
            .lock()
            .unwrap()
            .insert(name.to_owned(), value.to_owned());
    }

    pub(crate) async fn post_json(
        &self,
        path: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> TestResponse {
        let mut headers = headers.to_vec();
        headers.push(("content-type", "application/json"));
        self.send("POST", path, &headers, Body::from(body.to_owned()))
            .await
    }

    pub(crate) fn copy(&self) -> Self {
        Self {
            app: self.app,
            cookies: Mutex::new(self.cookies.lock().unwrap().clone()),
        }
    }

    pub(crate) async fn get(&self, path: &str) -> TestResponse {
        self.send("GET", path, &[], Body::empty()).await
    }

    pub(crate) async fn post_form(&self, path: &str, fields: &[(&str, &str)]) -> TestResponse {
        self.post_form_with(path, fields, &[]).await
    }

    pub(crate) async fn post_form_with(
        &self,
        path: &str,
        fields: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> TestResponse {
        let body = fields
            .iter()
            .map(|(name, value)| format!("{}={}", form_urlencode(name), form_urlencode(value)))
            .collect::<Vec<_>>()
            .join("&");
        let mut headers = headers.to_vec();
        headers.push(("content-type", "application/x-www-form-urlencoded"));
        self.send("POST", path, &headers, Body::from(body)).await
    }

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

fn form_urlencode(text: &str) -> String {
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

fn assets() -> AssetBundle {
    static BUNDLE: OnceLock<AssetBundle> = OnceLock::new();
    BUNDLE
        .get_or_init(|| {
            let exe = std::env::current_exe().unwrap();
            let dir = exe.with_extension("assets");
            let other_test_processes_bundling_the_same_dir =
                std::fs::File::create(exe.with_extension("assets.lock")).unwrap();
            other_test_processes_bundling_the_same_dir.lock().unwrap();
            let modified = |path: &std::path::Path| std::fs::metadata(path)?.modified();
            let bundled_since_built = modified(&dir.join(topcoat_asset::MANIFEST_NAME))
                .is_ok_and(|bundled| bundled >= modified(&exe).unwrap());
            if !bundled_since_built {
                let binary = std::fs::read(&exe).unwrap();
                let config = topcoat_asset::BundlerConfig::new().cache_dir(dir.join("cache"));
                topcoat_asset::Bundler::new(&config)
                    .bundle(&binary, &dir)
                    .unwrap();
            }
            AssetBundle::load_dir(&dir).unwrap()
        })
        .clone()
}
