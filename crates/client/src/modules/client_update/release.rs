use platform::update::Version;
use serde::Deserialize;

use super::source;
use crate::releases;

const LONGEST_NOTES: usize = 6000;
const HASH: &str = "sha256:";
const HASH_DIGITS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive {
    pub name: String,
    pub size: usize,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    NoPackage,
    NotSigned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub notes: String,
    pub archive: Result<Archive, Obstacle>,
}

#[derive(Deserialize)]
struct Listing {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

fn sha256(digest: &str) -> Option<String> {
    let digits = digest.strip_prefix(HASH)?;
    (digits.len() == HASH_DIGITS && digits.bytes().all(|b| b.is_ascii_hexdigit())).then(|| digits.to_ascii_lowercase())
}

fn archive(version: Version, assets: &[Asset], key: &str) -> Result<Archive, Obstacle> {
    let name = source::archive_name(version).ok_or(Obstacle::NoPackage)?;
    let named = |name: &str| assets.iter().find(|asset| asset.name == name);
    let asset = named(&name).ok_or(Obstacle::NoPackage)?;
    let size = usize::try_from(asset.size).ok().filter(|size| (1..=source::LARGEST_ARCHIVE).contains(size)).ok_or(Obstacle::NoPackage)?;
    let sha256 = asset.digest.as_deref().and_then(sha256).ok_or(Obstacle::NotSigned)?;
    if key.is_empty() || named(&releases::signature_name(&name)).is_none() {
        return Err(Obstacle::NotSigned);
    }
    Ok(Archive { size, sha256, name })
}

fn plain(notes: &str) -> String {
    let mut plain = String::new();
    for line in notes.lines() {
        let line = line.trim_end().trim_start_matches('#').trim_start().replace("**", "").replace('`', "");
        if line.is_empty() && (plain.is_empty() || plain.ends_with("\n\n")) {
            continue;
        }
        plain.extend(line.chars().filter(|c| !c.is_control()));
        plain.push('\n');
        if plain.len() > LONGEST_NOTES {
            let end = plain.floor_char_boundary(LONGEST_NOTES);
            plain.truncate(end);
            plain.push('…');
            break;
        }
    }
    plain.trim_end().to_string()
}

pub fn parse(listing: &[u8], key: &str) -> Option<Release> {
    let listing: Listing = serde_json::from_slice(listing).ok()?;
    let version: Version = listing.tag_name.strip_prefix('v')?.parse().ok()?;
    (!listing.draft && !listing.prerelease).then(|| Release {
        version,
        notes: plain(listing.body.as_deref().unwrap_or_default()),
        archive: archive(version, &listing.assets, key),
    })
}

pub fn newer_than(release: Release, current: Version) -> Option<Release> {
    (release.version > current).then_some(release)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "a key";

    fn listing(tag: &str, assets: &str) -> Vec<u8> {
        format!(r###"{{"tag_name":"{tag}","html_url":"https://example.test/x","body":"## v9.8.7\n\n\n- **room**: Add `one` thing","assets":[{assets}]}}"###)
            .into_bytes()
    }

    fn assets(digest: &str) -> String {
        let name = source::archive_name(Version::new(9, 8, 7)).unwrap_or_default();
        format!(r#"{{"name":"{name}","size":120,"digest":"{digest}"}},{{"name":"{name}.minisig","size":300,"digest":null}}"#)
    }

    #[test]
    fn a_signed_release_can_be_installed() {
        let digest = format!("sha256:{}", "Ab".repeat(32));
        let release = parse(&listing("v9.8.7", &assets(&digest)), KEY).expect("a release");
        assert_eq!((release.version, release.notes.as_str()), (Version::new(9, 8, 7), "v9.8.7\n\n- room: Add one thing"));
        assert_eq!(release.archive.map(|archive| (archive.size, archive.sha256)), Ok((120, "ab".repeat(32))));
    }

    #[test]
    fn without_a_key_a_signature_or_a_hash_it_is_only_announced() {
        let digest = format!("sha256:{}", "ab".repeat(32));
        let archive = |assets: &str, key| parse(&listing("v9.8.7", assets), key).expect("a release").archive;
        assert_eq!(archive(&assets(&digest), ""), Err(Obstacle::NotSigned));
        assert_eq!(archive(&assets("md5:1"), KEY), Err(Obstacle::NotSigned));
        assert_eq!(archive(&assets(&digest).replace("minisig", "txt"), KEY), Err(Obstacle::NotSigned));
        assert_eq!(archive("", KEY), Err(Obstacle::NoPackage));
        assert_eq!(archive(&assets(&digest).replace("120", "999999999999"), KEY), Err(Obstacle::NoPackage));
    }

    #[test]
    fn only_plain_releases_with_a_full_version_count() {
        for tag in ["9.8.7", "v9.8", "v9.8.7-beta", "nightly", "v9.8.7/../x"] {
            assert_eq!(parse(&listing(tag, ""), KEY), None, "{tag}");
        }
        let early = String::from_utf8(listing("v9.8.7", "")).expect("text").replacen('{', r#"{"prerelease":true,"#, 1);
        assert_eq!(parse(early.as_bytes(), KEY), None);
        assert_eq!(parse(b"{\"message\":\"Not Found\"}", KEY), None);
    }

    #[test]
    fn an_older_or_equal_release_is_never_offered() {
        let release = parse(&listing("v9.8.7", ""), KEY).expect("a release");
        assert_eq!(newer_than(release.clone(), Version::new(9, 8, 7)), None);
        assert_eq!(newer_than(release.clone(), Version::new(9, 10, 0)), None);
        assert!(newer_than(release, Version::new(9, 8, 6)).is_some());
    }

    #[test]
    fn long_notes_are_cut() {
        let notes = plain(&"ñandú\n".repeat(5000));
        assert!(notes.len() < LONGEST_NOTES + 8 && notes.ends_with('…'));
    }
}
