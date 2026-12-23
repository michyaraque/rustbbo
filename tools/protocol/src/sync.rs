use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::client::extract_client;
use crate::error::Error;
use crate::files::{OVERRIDES, VERSIONS, Versions, read_json, read_protocols, versions_data, write_json_if_changed};
use crate::http::{CDN, Fetcher, Found, HOTELS, discover_one, launcher_url, valid_hotel, valid_release};
use crate::matching::{Overrides, OverridesSection, build_protocol};

#[derive(Debug, Clone)]
pub struct SyncOptions {
    pub out_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub hotels: Vec<String>,
    pub threshold: f64,
    pub force: bool,
}

impl SyncOptions {
    pub fn defaults(root: &Path) -> Self {
        Self {
            out_dir: root.join("crates").join("proto").join("protocols"),
            cache_dir: root.join("cache").join("protocol"),
            hotels: HOTELS.iter().map(|hotel| (*hotel).to_string()).collect(),
            threshold: 0.9,
            force: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SyncResult {
    pub discovered: BTreeMap<String, Found>,
    pub failures: Vec<(String, String)>,
    pub written: Vec<String>,
    pub manifest_changed: bool,
}

fn load_launcher<F: Fetcher>(http: &F, cache_dir: &Path, release: &str, memory: &mut HashMap<String, String>) -> Result<String, Error> {
    if let Some(code) = memory.get(release) {
        return Ok(code.clone());
    }
    if !valid_release(release) {
        return Err(Error::msg(format!("invalid release {release}")));
    }
    let path = cache_dir.join(format!("{release}.js"));
    let mut code = match fs::read_to_string(&path) {
        Ok(code) => code,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    if code.is_empty() {
        let body = http.get(&launcher_url(release, CDN)?)?;
        fs::create_dir_all(cache_dir)?;
        fs::write(&path, &body)?;
        code = String::from_utf8(body).map_err(|_| Error::msg(format!("client {release} is not UTF-8")))?;
    }
    memory.insert(release.to_string(), code.clone());
    Ok(code)
}

pub fn synchronize<F: Fetcher, L: FnMut(&str)>(http: &F, options: &SyncOptions, log: &mut L) -> Result<SyncResult, Error> {
    let mut protocols = read_protocols(&options.out_dir)?;
    let previous: Versions = read_json::<Versions>(&options.out_dir.join(VERSIONS))?.unwrap_or_default();
    let overrides: Option<Overrides> = read_json::<Option<Overrides>>(&options.out_dir.join(OVERRIDES))?.flatten();
    let mut discovered = BTreeMap::new();
    let mut failures = Vec::new();
    for hotel in &options.hotels {
        if !valid_hotel(hotel) {
            return Err(Error::msg(format!("invalid hotel {hotel}")));
        }
        match discover_one(http, hotel) {
            Ok(found) => {
                discovered.insert(hotel.clone(), found);
            }
            Err(error) => {
                let message = error.to_string();
                log(&format!("warning: {hotel}: {message}"));
                failures.push((hotel.clone(), message));
            }
        }
    }
    if discovered.is_empty() {
        return Err(Error::msg("no hotel release could be discovered"));
    }
    let mut by_major: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    for (hotel, found) in &discovered {
        by_major.entry(found.major.clone()).or_default().entry(found.release.clone()).or_default().push(hotel.clone());
    }
    for (major, releases) in &by_major {
        if releases.len() > 1 {
            let detail: Vec<String> = releases.iter().map(|(release, hotels)| format!("{release} ({})", hotels.join(","))).collect();
            return Err(Error::msg(format!("hotels disagree on protocol {major}: {}", detail.join("; "))));
        }
    }
    let mut targets: Vec<(u64, String, String)> = by_major
        .iter()
        .filter_map(|(major, releases)| {
            let (release, _) = releases.iter().next()?;
            Some((major.parse::<u64>().unwrap_or(u64::MAX), major.clone(), release.clone()))
        })
        .collect();
    targets.sort_by_key(|(number, _, _)| *number);
    let mut memory = HashMap::new();
    let mut written = Vec::new();
    for (major_number, major, release) in targets {
        let current = protocols.get(&major).is_some_and(|protocol| protocol.release.build == release);
        let section: Option<&OverridesSection> = overrides.as_ref().and_then(|overrides| overrides.section(&release));
        if current && !options.force && section.is_none() {
            log(&format!("{major}: {release} is current"));
            continue;
        }
        let base = if let Some(existing) = protocols.get(&major) {
            existing.clone()
        } else {
            let Some((latest_major, latest)) = protocols.iter().max_by_key(|(major, _)| major.parse::<u64>().unwrap_or(0)) else {
                return Err(Error::msg(format!("no base protocol for {release}")));
            };
            let latest_number = latest_major.parse::<u64>().unwrap_or(0);
            if major_number < latest_number {
                log(&format!("{major}: skipping older protocol {release}"));
                continue;
            }
            latest.clone()
        };
        let base_release = base.release.build.clone();
        let base_code = load_launcher(http, &options.cache_dir, &base_release, &mut memory)?;
        let base_extract = extract_client(&base_code, &base_release)?;
        let target_code = load_launcher(http, &options.cache_dir, &release, &mut memory)?;
        let target_extract = extract_client(&target_code, &release)?;
        let built = build_protocol(&base_extract, &base, &target_extract, section, options.threshold)?;
        let path = options.out_dir.join(format!("{major}.json"));
        let changed = write_json_if_changed(&path, &built.protocol)?;
        if changed {
            written.push(major.clone());
        }
        let fresh = built.report.events.new_unmatched.len() + built.report.composers.new_unmatched.len();
        for (kind, counts) in [("incoming", &built.report.events.counts), ("outgoing", &built.report.composers.counts)] {
            if counts.usage + counts.order > 0 {
                log(&format!("{major}: {kind} messages told apart by where they are created {}, by their neighbours {}", counts.usage, counts.order));
            }
        }
        log(&format!(
            "{major}: {release} incoming {} outgoing {} new {}{}",
            built.protocol.incoming.len(),
            built.protocol.outgoing.len(),
            fresh,
            if changed { "" } else { " (unchanged)" }
        ));
        protocols.insert(major, built.protocol);
    }
    let mut manifest_hotels = BTreeMap::new();
    for hotel in &options.hotels {
        if let Some(found) = discovered.get(hotel) {
            manifest_hotels.insert(hotel.clone(), found.clone());
        } else if let Some(major) = previous.hotels.get(hotel) {
            manifest_hotels
                .insert(hotel.clone(), Found { release: previous.releases.get(major).cloned().unwrap_or_default(), major: major.clone() });
        }
    }
    let manifest = versions_data(&manifest_hotels, &options.hotels, &protocols);
    let manifest_changed = write_json_if_changed(&options.out_dir.join(VERSIONS), &manifest)?;
    log(&format!(
        "protocols: {}; manifest {}",
        if manifest.protocols.is_empty() { "none".to_string() } else { manifest.protocols.join(", ") },
        if manifest_changed { "updated" } else { "unchanged" }
    ));
    Ok(SyncResult { discovered, failures, written, manifest_changed })
}
