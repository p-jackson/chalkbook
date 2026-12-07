use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient, TestResponse, select};

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_COLOUR_TYPES_WITHOUT_ALPHA: [u8; 3] = [0, 2, 3];

fn head_link(response: &TestResponse, rel: &str) -> Option<String> {
    let html = response.html();
    let link = html
        .select(&select(&format!(r#"head link[rel="{rel}"]"#)))
        .next()?;
    link.attr("href").map(str::to_owned)
}

async fn opaque_png_sizes(app: &TestApp, url: &str) -> String {
    let response = app.get(url).await;
    assert_eq!(response.status, StatusCode::OK, "{url}");
    assert_eq!(response.content_type.as_deref(), Some("image/png"), "{url}");

    let png = response.bytes;
    assert!(png.starts_with(PNG_SIGNATURE), "{url} isn't a PNG");
    let header: &[u8; 26] = png.first_chunk().unwrap();
    assert!(
        PNG_COLOUR_TYPES_WITHOUT_ALPHA.contains(&header[25])
            && !png.windows(4).any(|chunk| chunk == b"tRNS"),
        "{url} has transparency"
    );
    let width = u32::from_be_bytes(header[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(header[20..24].try_into().unwrap());
    format!("{width}x{height}")
}

#[tokio::test]
async fn pages_link_a_favicon_and_a_touch_icon_served_logged_out() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for response in [
        app.get("/login").await,
        app.get("/signup").await,
        client.get("/workouts").await,
    ] {
        for (rel, sizes) in [("icon", "32x32"), ("apple-touch-icon", "180x180")] {
            let url = head_link(&response, rel).unwrap();

            assert_eq!(opaque_png_sizes(&app, &url).await, sizes, "{rel}");
        }
    }
}

#[tokio::test]
async fn the_manifest_lists_its_icons_served_logged_out() {
    let app = TestApp::new().await;

    let response = app.get("/manifest.webmanifest").await;

    let manifest: serde_json::Value = serde_json::from_str(&response.body).unwrap();
    let mut listed = Vec::new();
    for icon in manifest["icons"].as_array().unwrap() {
        let sizes = icon["sizes"].as_str().unwrap();
        let url = icon["src"].as_str().unwrap();
        assert_eq!(icon["type"], "image/png", "{url}");
        assert_eq!(opaque_png_sizes(&app, url).await, sizes, "{url}");
        listed.push((sizes, icon["purpose"].as_str().unwrap()));
    }
    assert_eq!(
        listed,
        [
            ("192x192", "any"),
            ("512x512", "any"),
            ("512x512", "maskable"),
        ]
    );
}
