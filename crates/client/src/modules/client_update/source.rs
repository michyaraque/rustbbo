use platform::update::{Package, Reach, Version};

pub const UPDATE_PUBLIC_KEY: &str = "RWThOS2n4HSOZOYRi10RD1D0TGzbwY7rWQ5fxaFIVvXTj9uh5YM/SeV/";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LARGEST_LISTING: usize = 1 << 20;
pub const LARGEST_SIGNATURE: usize = 64 << 10;
pub const LARGEST_ARCHIVE: usize = 128 << 20;
pub const LARGEST_EXECUTABLE: usize = 512 << 20;

const LATEST: &str = "https://api.github.com/repos/michyaraque/rustbbo/releases/latest";
const PAGE: &str = "https://github.com/michyaraque/rustbbo/releases";
const FILES: &str = "https://github.com/michyaraque/rustbbo/releases/download";
const HOSTS: [&str; 4] = ["api.github.com", "github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"];
const NAME: &str = "rustbbo";
const TEST_SOURCE: &str = "client.update.url=";

pub const EXECUTABLE: &str = if cfg!(windows) { "rustbbo.exe" } else { "rustbbo" };
pub const PACKAGE: Package = if cfg!(windows) { Package::Zip } else { Package::TarGz };

const SYSTEM: Option<&str> = if cfg!(all(windows, target_arch = "x86_64")) {
    Some("windows-x64")
} else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some("macos-arm64")
} else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
    Some("macos-x64")
} else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some("linux-x64")
} else {
    None
};

pub fn archive_name(version: Version) -> Option<String> {
    let extension = match PACKAGE {
        Package::Zip => "zip",
        Package::TarGz => "tar.gz",
    };
    SYSTEM.map(|system| format!("{NAME}-v{version}-{system}.{extension}"))
}

pub fn archive_version(name: &str) -> Option<Version> {
    let version = name.strip_prefix(NAME)?.strip_prefix("-v")?.split('-').next()?.parse().ok()?;
    (archive_name(version)? == name).then_some(version)
}

pub fn signature_name(archive: &str) -> String {
    format!("{archive}.minisig")
}

pub fn page(version: Option<Version>) -> String {
    version.map_or_else(|| PAGE.into(), |version| format!("{PAGE}/tag/v{version}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Official,
    Tests,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub origin: Origin,
    pub latest: String,
    files: String,
    pub reach: Reach,
}

impl Source {
    pub fn of_arguments(variables: &[String]) -> Self {
        let test = variables.iter().filter_map(|line| line.strip_prefix(TEST_SOURCE)).find(|url| Reach::Loopback.allows(url));
        match test {
            Some(url) => {
                let base = url.rsplit_once('/').map_or(url, |(base, _)| base);
                Self { origin: Origin::Tests, latest: url.into(), files: format!("{base}/download"), reach: Reach::Loopback }
            }
            None => Self { origin: Origin::Official, latest: LATEST.into(), files: FILES.into(), reach: Reach::Hosts(&HOSTS) },
        }
    }

    pub fn file(&self, version: Version, name: &str) -> String {
        format!("{}/v{version}/{name}", self.files)
    }

    pub fn host(&self) -> &str {
        self.files.split('/').nth(2).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_of_the_releases_is_a_valid_one() {
        assert!(minisign_verify::PublicKey::from_base64(UPDATE_PUBLIC_KEY).is_ok());
    }

    #[test]
    fn the_official_addresses_are_fixed_and_allowed() {
        let source = Source::of_arguments(&[]);
        assert_eq!((source.origin, source.host()), (Origin::Official, "github.com"));
        let file = source.file(Version::new(1, 2, 3), "a.zip");
        assert!(source.reach.allows(&source.latest) && source.reach.allows(&file));
        assert!(page(Some(Version::new(1, 2, 3))).ends_with("/releases/tag/v1.2.3"));
    }

    #[test]
    fn an_argument_only_leads_to_the_own_machine() {
        let chosen = |line: &str| Source::of_arguments(&["other=1".into(), line.into()]);
        let local = chosen("client.update.url=http://127.0.0.1:8080/latest");
        assert_eq!((local.origin, local.host()), (Origin::Tests, "127.0.0.1:8080"));
        assert_eq!(local.file(Version::new(1, 2, 3), "a.zip"), "http://127.0.0.1:8080/download/v1.2.3/a.zip");
        for other in
            ["client.update.url=https://example.test/latest", "client.update.url=http://example.test:80/latest", "client.update.url="]
        {
            assert_eq!(chosen(other).origin, Origin::Official, "{other}");
        }
    }

    #[test]
    fn a_package_name_carries_its_version_and_system() {
        let Some(name) = archive_name(Version::new(1, 2, 3)) else { return };
        assert_eq!(archive_version(&name), Some(Version::new(1, 2, 3)));
        assert_eq!(archive_version("rustbbo-v1.2.3-other-system.zip"), None);
        assert_eq!(archive_version("other-v1.2.3-windows-x64.zip"), None);
    }
}
