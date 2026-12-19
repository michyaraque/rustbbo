use std::collections::HashSet;
use std::path::{Path, PathBuf};

use protocol_sync::error::Error;
use protocol_sync::files::OVERRIDES;
use protocol_sync::http::{HOTELS, Http, valid_hotel};
use protocol_sync::sync::{SyncOptions, synchronize};

const USAGE: &str = "usage: cargo run --locked -p protocol-sync -- [options]
  --out <dir>             protocol folder (default crates/proto/protocols)
  --cache <dir>           downloaded client cache (default cache/protocol)
  --hotels <a,b,...>      hotels to check (default all supported hotels and sandbox)
  --min-similarity <0-1>  fuzzy match threshold (default 0.9)
  --force                 regenerate even when the release is current
  --help                  show this help";

enum Parsed {
    Help,
    Run(SyncOptions),
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn resolve(path: &str, current: &Path) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() { path.to_path_buf() } else { current.join(path) }
}

fn parse_options(arguments: &[String]) -> Result<Parsed, String> {
    let mut out = repo_root().join("crates").join("proto").join("protocols");
    let mut cache = repo_root().join("cache").join("protocol");
    let mut hotel_values = HOTELS.join(",");
    let mut threshold = "0.9".to_string();
    let mut force = false;
    let mut index = 0;
    while index < arguments.len() {
        let name = &arguments[index];
        if name == "--help" || name == "-h" {
            return Ok(Parsed::Help);
        }
        if name == "--force" {
            force = true;
            index += 1;
            continue;
        }
        if !["--out", "--cache", "--hotels", "--min-similarity"].contains(&name.as_str()) {
            return Err(format!("unknown option {name}"));
        }
        let Some(value) = arguments.get(index + 1) else {
            return Err(format!("{name} needs a value"));
        };
        if value.starts_with("--") {
            return Err(format!("{name} needs a value"));
        }
        match name.as_str() {
            "--out" => out = PathBuf::from(value),
            "--cache" => cache = PathBuf::from(value),
            "--hotels" => hotel_values = value.clone(),
            "--min-similarity" => threshold = value.clone(),
            _ => {}
        }
        index += 2;
    }
    let current = std::env::current_dir().map_err(|error| error.to_string())?;
    let mut hotels = Vec::new();
    let mut seen = HashSet::new();
    for hotel in hotel_values.split(',').map(str::trim).filter(|hotel| !hotel.is_empty()) {
        if !seen.insert(hotel.to_string()) {
            continue;
        }
        hotels.push(hotel.to_string());
    }
    if hotels.is_empty() || hotels.iter().any(|hotel| !valid_hotel(hotel)) {
        return Err("invalid hotel list".into());
    }
    let threshold: f64 = threshold.parse().map_err(|_| "min-similarity must be between 0 and 1".to_string())?;
    if !threshold.is_finite() || !(0.0..=1.0).contains(&threshold) {
        return Err("min-similarity must be between 0 and 1".into());
    }
    Ok(Parsed::Run(SyncOptions {
        out_dir: resolve(&out.to_string_lossy(), &current),
        cache_dir: resolve(&cache.to_string_lossy(), &current),
        hotels,
        threshold,
        force,
    }))
}

fn report_error(error: &Error, out_dir: &Path) {
    if let Error::Mismatch(mismatch) = error {
        eprintln!("{mismatch}");
        for (kind, report) in [("incoming", &mismatch.report.events), ("outgoing", &mismatch.report.composers)] {
            if !report.quarantined_old.is_empty() {
                eprintln!("  quarantined {kind}: {}", report.quarantined_old.join(", "));
            }
            if !report.new_unmatched.is_empty() {
                let unnamed: Vec<String> = report.new_unmatched.iter().map(|entry| format!("{}:{}", entry.id, entry.class_var)).collect();
                eprintln!("  unnamed {kind}: {}", unnamed.join(", "));
            }
        }
        eprintln!("resolve in {} under {}", out_dir.join(OVERRIDES).display(), mismatch.report.release);
    } else {
        eprintln!("{error}");
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse_options(&arguments) {
        Ok(Parsed::Help) => {
            println!("{USAGE}");
            std::process::exit(0);
        }
        Ok(Parsed::Run(options)) => options,
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            std::process::exit(1);
        }
    };
    let http = Http::new();
    let mut log = |message: &str| println!("{message}");
    match synchronize(&http, &options, &mut log) {
        Ok(_) => std::process::exit(0),
        Err(error) => {
            report_error(&error, &options.out_dir);
            std::process::exit(1);
        }
    }
}
