use ahash::AHashMap;
use assets::fetch::Http;
use serde::Deserialize;

use super::sprites::{Sprite, Sprites};

const ARCHIVE_PREFIX: &str = "habbo-";

#[derive(Deserialize)]
struct BundleEntry {
    name: String,
    file: String,
}

#[derive(Deserialize)]
struct BundleAlias {
    name: String,
    #[serde(rename = "ref")]
    target: String,
    #[serde(default)]
    params: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize, Default)]
struct BundleMeta {
    #[serde(default)]
    aliases: Vec<BundleAlias>,
}

#[derive(Deserialize)]
struct BundleIndex {
    entries: Vec<BundleEntry>,
    #[serde(default)]
    meta: BundleMeta,
}

fn alias(files: &mut AHashMap<Box<str>, Box<str>>, aliases: impl Iterator<Item = (String, String)>) {
    for (name, target) in aliases {
        if let Some(file) = files.get(target.as_str()).cloned() {
            files.entry(name.into_boxed_str()).or_insert(file);
        }
    }
}

pub(super) fn sprites<'a>(
    files: &AHashMap<Box<str>, Box<str>>,
    aliases: impl Iterator<Item = (&'a str, &'a str, &'a serde_json::Map<String, serde_json::Value>)>,
) -> Sprites {
    aliases
        .filter(|(name, ..)| !files.contains_key(*name))
        .filter_map(|(name, target, params)| Some((name.into(), Sprite::of_alias(target, params)?)))
        .collect()
}

pub struct Bundle {
    base: String,
    files: AHashMap<Box<str>, Box<str>>,
    pub(super) sprites: Sprites,
}

impl Bundle {
    pub async fn load(http: &Http, root: &str, folder: &str) -> Result<Self, String> {
        let root = root.trim_end_matches('/');
        if root.starts_with("http") {
            return Self::archive(http, &format!("{root}/{ARCHIVE_PREFIX}{folder}.hab")).await;
        }
        let base = format!("file://{root}/{folder}");
        let index: BundleIndex = serde_json::from_str(&http.get_text(&format!("{base}/bundle.json")).await.map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let mut files: AHashMap<Box<str>, Box<str>> =
            index.entries.into_iter().map(|e| (e.name.into_boxed_str(), e.file.into_boxed_str())).collect();
        let sprites = sprites(&files, index.meta.aliases.iter().map(|a| (a.name.as_str(), a.target.as_str(), &a.params)));
        alias(&mut files, index.meta.aliases.into_iter().filter(|a| a.params.is_empty()).map(|a| (a.name, a.target)));
        Ok(Self { base, files, sprites })
    }

    pub(super) async fn archive(http: &Http, url: &str) -> Result<Self, String> {
        let archive = assets::hab::HabArchive::parse(http.get(url).await.map_err(|e| e.to_string())?).map_err(|e| format!("{url}: {e}"))?;
        let mut files: AHashMap<Box<str>, Box<str>> =
            archive.entries.iter().map(|e| (e.name.clone().into_boxed_str(), e.name.clone().into_boxed_str())).collect();
        alias(&mut files, archive.aliases.iter().filter(|a| a.is_rename()).map(|a| (a.name.clone(), a.target.clone())));
        let sprites = sprites(&files, archive.aliases.iter().map(|a| (a.name.as_str(), a.target.as_str(), &a.params)));
        http.mount(url, std::sync::Arc::new(archive));
        Ok(Self { base: url.to_string(), files, sprites })
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn files(&self) -> &AHashMap<Box<str>, Box<str>> {
        &self.files
    }

    pub fn url(&self, name: &str) -> Option<String> {
        self.files.get(name).map(|f| format!("{}/{f}", self.base))
    }

    pub async fn text(&self, http: &Http, name: &str) -> Result<String, String> {
        let url = self.url(name).ok_or_else(|| format!("{name} missing from bundle"))?;
        http.get_text(&url).await.map_err(|e| e.to_string())
    }
}
