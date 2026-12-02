use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{io::Write, path::Path, time::Duration};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

pub struct FontCatalog(Vec<Font>);

impl Default for FontCatalog {
    fn default() -> Self {
        Self(serde_json::from_str(include_str!("noto-fonts.json")).expect("Invalid bundled font catalog"))
    }
}

#[derive(Deserialize)]
struct Font {
    id: String,
    url: String,
    bytes: usize,
    sha256: String,
    #[serde(skip)]
    download: Mutex<()>,
}

impl Font {
    fn matches(&self, data: &[u8]) -> bool {
        data.len() == self.bytes && format!("{:x}", Sha256::digest(data)) == self.sha256
    }

    async fn load(&self, directory: &Path) -> anyhow::Result<Vec<u8>> {
        let _guard = self.download.lock().await;
        let path = directory.join(format!("{}-{}.ttf", self.id, &self.sha256[..16]));
        if tokio::fs::metadata(&path).await.is_ok_and(|metadata| metadata.len() == self.bytes as u64) {
            if let Ok(bytes) = tokio::fs::read(&path).await {
                if self.matches(&bytes) {
                    return Ok(bytes);
                }
            }
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        let mut response = client.get(&self.url).send().await?.error_for_status()?;
        let mut bytes = Vec::with_capacity(self.bytes);
        while let Some(chunk) = response.chunk().await? {
            anyhow::ensure!(bytes.len() + chunk.len() <= self.bytes, "Unexpected font size");
            bytes.extend_from_slice(&chunk);
        }
        anyhow::ensure!(self.matches(&bytes), "Font checksum mismatch");
        tokio::fs::create_dir_all(directory).await?;
        let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
        temporary.write_all(&bytes)?;
        temporary.persist(path)?;
        Ok(bytes)
    }
}

async fn read_font(app: AppHandle, id: &str) -> anyhow::Result<Vec<u8>> {
    let catalog = app.state::<FontCatalog>();
    let font = catalog.0.iter().find(|font| font.id == id).ok_or_else(|| anyhow::anyhow!("Unknown font"))?;
    font.load(&app.path().app_cache_dir()?.join("fonts")).await
}

pub fn serve(
    context: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let id = request.uri().path().trim_start_matches('/').to_owned();
    tauri::async_runtime::spawn(async move {
        let result = read_font(app, &id).await;
        let response = tauri::http::Response::builder()
            .status(if result.is_ok() { 200 } else { 503 })
            .header("Content-Type", "font/ttf")
            .header("Access-Control-Allow-Origin", "*")
            .body(result.unwrap_or_default())
            .expect("static font response headers");
        responder.respond(response);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_covers_supported_languages_and_pins_each_download() {
        let catalog = FontCatalog::default();
        for family in ["sans", "serif"] {
            for language in ["ja", "en", "zh-CN"] {
                let id = format!("{family}-{language}");
                let font = catalog.0.iter().find(|font| font.id == id).unwrap();
                assert!(font.url.starts_with("https://raw.githubusercontent.com/google/fonts/"));
                assert_eq!(font.sha256.len(), 64);
                assert!(font.bytes > 0);
            }
        }
        let bytes = b"example font";
        let font = Font {
            id: "fixture".into(),
            url: String::new(),
            bytes: bytes.len(),
            sha256: format!("{:x}", Sha256::digest(bytes)),
            download: Mutex::new(()),
        };
        assert!(font.matches(bytes));
        assert!(!font.matches(b"another font"));
    }
}
