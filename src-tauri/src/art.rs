//! Cover art fetched by the core and cached on disk. The Linux webview does not have to reach the image hosts
//! itself, and a picture is only downloaded once.

use axum::extract::{Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Only known artwork hosts over HTTPS, so this cannot be used to reach anything else on the network.
/// The page keeps the same list (`artSrc` in app.js).
fn allowed(url: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(url) else { return false };
    let Some(host) = u.host_str() else { return false };
    u.scheme() == "https"
        && ["ytimg.com", "googleusercontent.com", "ggpht.com", "scdn.co"]
            .iter()
            .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

fn image_type(b: &[u8]) -> Option<&'static str> {
    match b {
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        _ => None,
    }
}

fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_default()
    })
}

fn image(bytes: Vec<u8>, kind: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "public, max-age=604800"),
        ],
        bytes,
    )
        .into_response()
}

pub async fn serve(
    State(st): State<Arc<crate::api::AppState>>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let Some(url) = q.get("u").filter(|u| allowed(u)) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let dir = st.store.dir.join("cache").join("art");
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    let path = dir.join(format!("{:016x}", h.finish()));
    if let Ok(bytes) = tokio::fs::read(&path).await {
        if let Some(kind) = image_type(&bytes) {
            return image(bytes, kind);
        }
    }
    let fetched = async {
        let mut r = client().get(url.as_str()).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        let mut body = Vec::new();
        while let Some(chunk) = r.chunk().await.ok()? {
            body.extend_from_slice(&chunk);
            if body.len() > MAX_BYTES {
                return None;
            }
        }
        Some(body)
    };
    let Some(bytes) = fetched.await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(kind) = image_type(&bytes) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // Write then rename, so a half-written file is never served.
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tmp = path.with_extension(format!("{}.part", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    if tokio::fs::create_dir_all(&dir).await.is_ok() && tokio::fs::write(&tmp, &bytes).await.is_ok() {
        let _ = tokio::fs::rename(&tmp, &path).await;
    }
    image(bytes, kind)
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn only_artwork_hosts() {
        assert!(allowed("https://i.ytimg.com/vi/abc/mqdefault.jpg"));
        assert!(allowed("https://lh3.googleusercontent.com/x=w60-h60"));
        assert!(!allowed("http://i.ytimg.com/vi/abc/mqdefault.jpg"));
        assert!(!allowed("https://evilytimg.com/a.jpg"));
        assert!(!allowed("https://127.0.0.1/a.jpg"));
        assert!(!allowed("https://i.ytimg.com@evil.example/a.jpg"));
    }
}
