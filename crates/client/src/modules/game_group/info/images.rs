use std::hash::{Hash, Hasher};

use ahash::{AHashMap, AHashSet, AHasher};
use assets::fetch::Fetcher;
use assets::image::{Rgba, decode_png};
use bytes::Bytes;
use proto::messages::GroupEditorData;

use super::badge::{self, Piece};
use crate::engine::assets::Decoded;
use crate::imaging::group_badge::{key, small_key};
use crate::host::Ctx;

const BADGE_URL: &str = "group.badge.url";
const IMAGER_DATA: &str = "%imagerdata%";
const BADGE_PATH: &str = "/habbo-imaging/badge/";
const BRAND_HOST: &str = "habbo.";
const EDITOR_TIMEOUT: f64 = 10.0;
const FETCH_WORKERS: usize = 2;
const PART_BUDGET: usize = 2 * 1024 * 1024;

enum Part {
    Ready(Rgba),
    Failed,
}

enum Editor {
    Missing,
    Asked(f64),
    Ready(GroupEditorData),
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    pub compose: Option<String>,
}

fn host_is_brand(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let tail = |at: usize| {
        host[at..]
            .strip_prefix(BRAND_HOST)
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_lowercase() || b == b'.'))
    };
    tail(0) || host.match_indices('.').any(|(i, _)| tail(i + 1))
}

fn imaging_code(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
    if !host_is_brand(host.split(':').next().unwrap_or(host)) {
        return None;
    }
    let path = format!("/{}", path.split(['?', '#']).next().unwrap_or(""));
    let lower = path.to_ascii_lowercase();
    let at = lower.find(BADGE_PATH)?;
    let file = &lower[at + BADGE_PATH.len()..];
    let (code, ext) = file.split_once('.')?;
    let valid = !code.is_empty() && code.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    (valid && (ext == "png" || ext == "gif")).then(|| code.to_string())
}

fn gif_to_png(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    let found = lower.match_indices(".gif").map(|(i, _)| i).find(|&i| url[i + 4..].chars().next().is_none_or(|c| c == '?' || c == '#'));
    match found {
        Some(at) => format!("{}.png{}", &url[..at], &url[at + 4..]),
        None => url.to_string(),
    }
}

pub fn source(template: &str, code: &str) -> Option<Source> {
    if code.is_empty() || template.is_empty() {
        return None;
    }
    let url = gif_to_png(&template.replace(IMAGER_DATA, code));
    let compose = imaging_code(&url);
    Some(Source { url, compose })
}

fn decode(bytes: Bytes) -> Result<Rgba, String> {
    decode_png(&bytes).map_err(|e| e.to_string())
}

#[derive(Default)]
pub struct BadgeImages {
    fetcher: Option<Fetcher<Rgba>>,
    parts: AHashMap<String, Part>,
    wanted: AHashSet<String>,
    fallback: AHashSet<String>,
    editor: Option<Editor>,
    template: Option<String>,
    kept: Option<u64>,
}

impl BadgeImages {
    pub fn editor_data(&self) -> Option<&GroupEditorData> {
        match &self.editor {
            Some(Editor::Ready(data)) => Some(data),
            _ => None,
        }
    }

    pub fn set_editor_data(&mut self, data: GroupEditorData) {
        self.editor = Some(Editor::Ready(data));
    }

    fn template(&mut self, ctx: &Ctx) -> String {
        if self.template.is_none() {
            let value = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(BADGE_URL));
            if value.is_some() {
                self.template = value;
            }
        }
        self.template.clone().unwrap_or_default()
    }

    pub fn asset(&mut self, ctx: &Ctx, code: &str) -> Option<String> {
        let source = source(&self.template(ctx), code)?;
        match source.compose {
            Some(code) if !self.fallback.contains(&code) => {
                let key = key(&code);
                self.wanted.insert(code);
                Some(key)
            }
            _ => Some(source.url),
        }
    }

    pub fn keep<'a>(&mut self, ctx: &Ctx, codes: impl Iterator<Item = &'a str> + Clone) {
        let mut seen = AHasher::default();
        ctx.state.assets.evictions().hash(&mut seen);
        codes.clone().for_each(|code| code.hash(&mut seen));
        let seen = seen.finish();
        if self.kept == Some(seen) {
            return;
        }
        for code in codes {
            self.asset(ctx, code);
        }
        self.kept = self.template.is_some().then_some(seen);
    }

    pub fn request_editor_data(&mut self, ctx: &mut Ctx) {
        if matches!(self.editor, None | Some(Editor::Missing)) {
            ctx.send("GetGuildEditorData", |_| {});
            self.editor = Some(Editor::Asked(ctx.time()));
        }
    }

    pub fn update(&mut self, ctx: &mut Ctx) {
        if self.wanted.is_empty() {
            return;
        }
        if self.editor_data().is_none() {
            self.request_editor_data(ctx);
            if let Some(Editor::Asked(since)) = self.editor
                && ctx.time() - since > EDITOR_TIMEOUT
            {
                self.editor = Some(Editor::Unavailable);
            }
            if matches!(self.editor, Some(Editor::Unavailable)) {
                self.fallback.extend(self.wanted.drain());
                self.editor = Some(Editor::Missing);
            }
            return;
        }
        let fetcher = self.fetcher.get_or_insert_with(|| Fetcher::new(ctx.state.assets.http.clone(), FETCH_WORKERS));
        while let Some(done) = fetcher.poll() {
            let part = match done.result {
                Ok(image) => Part::Ready(image),
                Err(e) => {
                    log::warn!("badge part {}: {e}", done.key);
                    Part::Failed
                }
            };
            self.parts.insert(done.key, part);
        }
        let wanted: Vec<String> = self.wanted.iter().cloned().collect();
        for code in wanted {
            let normal = key(&code);
            let small = small_key(&normal);
            if ctx.state.assets.contains(&normal) && ctx.state.assets.contains(&small) {
                self.wanted.remove(&code);
                continue;
            }
            match self.try_compose(&code) {
                Some(Ok(image)) => {
                    let half = assets::image::half_nearest(&image);
                    let has_normal = ctx.state.assets.contains(&normal);
                    let has_small = ctx.state.assets.contains(&small);
                    if !has_normal {
                        ctx.state.assets.adopt(&normal, Decoded::Image(image));
                    }
                    if !has_small {
                        ctx.state.assets.adopt(&small, Decoded::Image(half));
                    }
                    self.wanted.remove(&code);
                }
                Some(Err(())) => {
                    self.wanted.remove(&code);
                    self.fallback.insert(code);
                }
                None => {}
            }
        }
        self.trim();
    }

    fn try_compose(&mut self, code: &str) -> Option<Result<Rgba, ()>> {
        let data = self.editor_data()?;
        let layers: Vec<_> = badge::layers(code)
            .into_iter()
            .filter_map(|layer| {
                let part = badge::part(data, &layer)?;
                let mask = Some(&part.mask_file_name).filter(|m| !m.is_empty()).map(|m| badge::part_url(m));
                Some((badge::part_url(&part.file_name), mask, badge::tint(data, &layer), layer.position))
            })
            .collect();
        let mut missing = Vec::new();
        for url in layers.iter().flat_map(|(image, mask, _, _)| std::iter::once(image).chain(mask)) {
            match self.parts.get(url) {
                Some(Part::Failed) => return Some(Err(())),
                Some(Part::Ready(_)) => {}
                None => missing.push(url.clone()),
            }
        }
        if !missing.is_empty() {
            let fetcher = self.fetcher.as_mut()?;
            for url in missing {
                fetcher.request(&url, &url, decode);
            }
            return None;
        }
        let ready = |url: &String| match self.parts.get(url) {
            Some(Part::Ready(image)) => Some(image),
            _ => None,
        };
        let pieces: Vec<Piece> = layers
            .iter()
            .filter_map(|(image, mask, tint, position)| {
                Some(Piece { image: ready(image)?, mask: mask.as_ref().and_then(ready), tint: *tint, position: *position })
            })
            .collect();
        Some(Ok(badge::compose(&pieces)))
    }

    fn trim(&mut self) {
        let bytes: usize = self.parts.values().map(|p| if let Part::Ready(i) = p { i.pixels.len() } else { 0 }).sum();
        if bytes > PART_BUDGET && self.wanted.is_empty() {
            self.parts.retain(|_, p| matches!(p, Part::Failed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imaging_urls_on_brand_hosts_are_composed() {
        let template = "https://www.habbo.com/habbo-imaging/badge/%imagerdata%.gif";
        let composed = source(template, "B0503Xs09114").unwrap();
        assert_eq!(composed.compose.as_deref(), Some("b0503xs09114"));
        assert_eq!(composed.url, "https://www.habbo.com/habbo-imaging/badge/B0503Xs09114.png");
        let direct = source("https://example.org/habbo-imaging/badge/%imagerdata%.gif", "b0101").unwrap();
        assert_eq!((direct.url.as_str(), direct.compose), ("https://example.org/habbo-imaging/badge/b0101.png", None));
        assert_eq!(source("https://example.org/b/%imagerdata%.gif?v=1", "b0101").unwrap().url, "https://example.org/b/b0101.png?v=1");
        assert_eq!(source(template, ""), None);
        assert!(host_is_brand("images.habbo.com.br") && !host_is_brand("nothabbo.com") && !host_is_brand("habbo."));
    }
}
