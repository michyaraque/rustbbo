use assets::fetch::Http;

use super::bundle::Bundle;

const ARCHIVE_ROOT: &str = "/generated";
const INCLUDE_ROOT: &str = "/local_include";
const LOCAL_INCLUDE_ROOT: &str = "/include";

pub struct Include {
    pub name: &'static str,
    pub json: bytes::Bytes,
    pub png: bytes::Bytes,
}

async fn include_bundle(http: &Http, root: &str, name: &str) -> Result<Bundle, String> {
    let root = root.trim_end_matches('/');
    match root.strip_suffix(ARCHIVE_ROOT) {
        Some(release) if root.starts_with("http") => Bundle::archive(http, &format!("{release}{INCLUDE_ROOT}/{name}.hab")).await,
        _ => Bundle::load(http, &format!("{}{LOCAL_INCLUDE_ROOT}", root.trim_end_matches("/assets")), name).await,
    }
}

pub(super) async fn bundle_bytes(http: &Http, bundle: &Bundle, entry: &str) -> Result<bytes::Bytes, String> {
    let url = bundle.url(entry).ok_or(format!("{entry} missing"))?;
    http.get(&url).await.map_err(|e| e.to_string())
}

impl Include {
    pub async fn load(http: &Http, root: &str, name: &'static str) -> Result<Self, String> {
        let bundle = include_bundle(http, root, name).await?;
        Ok(Self {
            name,
            json: bundle_bytes(http, &bundle, &format!("{name}.json")).await?,
            png: bundle_bytes(http, &bundle, &format!("{name}.png")).await?,
        })
    }

    pub async fn json(http: &Http, root: &str, name: &str) -> Result<String, String> {
        let bundle = include_bundle(http, root, name).await?;
        String::from_utf8(bundle_bytes(http, &bundle, &format!("{name}.json")).await?.to_vec()).map_err(|e| e.to_string())
    }
}
