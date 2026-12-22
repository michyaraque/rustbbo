use std::fmt::Display;
use std::path::Path;

use platform::update::{self, Installation, Keep, Progress, Record, Transfer, TransferError, UnpackError, Version};

use super::downloads::{Download, Downloads};
use super::machine::Problem;
use super::release::{self, Release};
use super::signature;
use super::source::{self, Source};

const PRIVATE_VARIABLES: &[&str] = &["OC_TICKET", "OC_FINGERPRINT"];
const WHOLE: usize = 100;

#[derive(Debug, Clone)]
pub struct Workshop {
    pub source: Source,
    pub running: Version,
    key: String,
    installation: Option<Installation>,
    downloads: Option<Downloads>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub kept: Option<Version>,
    pub record: Option<Record>,
}

fn noted<E: Display>(problem: impl FnOnce(E) -> Problem) -> impl FnOnce(E) -> Problem {
    move |error| {
        log::warn!("update: {error}");
        problem(error)
    }
}

impl Workshop {
    pub fn open(variables: &[String], cache: Option<&Path>) -> Option<Self> {
        Some(Self {
            source: Source::of_arguments(variables),
            running: source::CURRENT_VERSION.parse().ok()?,
            key: source::UPDATE_PUBLIC_KEY.into(),
            installation: Installation::current(PRIVATE_VARIABLES),
            downloads: cache.map(Downloads::inside),
        })
    }

    pub fn files(&self) -> Option<(&Path, &Path)> {
        self.installation.as_ref().map(|installation| (installation.executable(), installation.previous()))
    }

    pub fn inspect(&self) -> Found {
        Found {
            kept: self.downloads.as_ref().and_then(|downloads| downloads.kept(self.running)),
            record: self.installation.as_ref().and_then(|installation| installation.inspect(self.running)),
        }
    }

    pub fn look(&self) -> Result<Option<Release>, TransferError> {
        let listing = Transfer::new(self.source.reach).fetch(&self.source.latest, source::LARGEST_LISTING, |_| Progress::Continue)?;
        let latest = release::parse(&listing, &self.key);
        Ok(latest.and_then(|latest| release::newer_than(latest, self.running)))
    }

    pub fn download(&self, release: &Release, mut report: impl FnMut(u8) -> Progress) -> Result<(), Problem> {
        let archive = release.archive.as_ref().map_err(|_| Problem::NotSigned)?;
        let installation = self.installation.as_ref().ok_or(Problem::ReadOnly)?;
        let downloads = self.downloads.as_ref().ok_or(Problem::Files)?;
        installation.check_writable().map_err(noted(Problem::from))?;
        let transfer = Transfer::new(self.source.reach);
        let address = |name: &str| self.source.file(release.version, name);
        let signature_name = source::signature_name(&archive.name);
        let signature =
            transfer.fetch(&address(&signature_name), source::LARGEST_SIGNATURE, |_| report(0)).map_err(noted(Problem::from))?;
        let percent = |arrived: usize| (arrived * WHOLE / archive.size.max(1)).min(WHOLE) as u8;
        let bytes =
            transfer.fetch(&address(&archive.name), archive.size, |arrived| report(percent(arrived))).map_err(noted(Problem::from))?;
        if bytes.len() != archive.size || !signature::has_hash(&bytes, &archive.sha256) {
            return Err(Problem::Damaged);
        }
        signature::verify(&self.key, &archive.name, &bytes, &signature).map_err(|_| Problem::NotSigned)?;
        if report(WHOLE as u8) == Progress::Cancel {
            return Err(Problem::Network);
        }
        downloads.store(&Download { name: archive.name.clone(), archive: bytes, signature }).map_err(noted(|_| Problem::Files))
    }

    fn executable(&self, version: Version) -> Result<Vec<u8>, Problem> {
        let downloads = self.downloads.as_ref().ok_or(Problem::Files)?;
        let download = downloads.load(version).map_err(noted(|_| Problem::Damaged))?;
        signature::verify(&self.key, &download.name, &download.archive, &download.signature).map_err(|_| Problem::NotSigned)?;
        update::unpack(source::PACKAGE, &download.archive, source::EXECUTABLE, source::LARGEST_EXECUTABLE).map_err(noted(
            |error| match error {
                UnpackError::Missing(_) => Problem::Unusable,
                UnpackError::TooLarge | UnpackError::Unreadable(_) => Problem::Damaged,
            },
        ))
    }

    pub fn install(&self, version: Version) -> Result<(), Problem> {
        if version <= self.running {
            return Err(Problem::AlreadyReplaced);
        }
        let installation = self.installation.as_ref().ok_or(Problem::ReadOnly)?;
        let executable = self.executable(version)?;
        installation.install(&executable, version, self.running).map_err(noted(Problem::from))?;
        self.clear();
        Ok(())
    }

    pub fn restore(&self) -> Result<(), Problem> {
        let installation = self.installation.as_ref().ok_or(Problem::Unusable)?;
        installation.restore().map_err(noted(Problem::from))
    }

    pub fn clear(&self) {
        if let Some(Err(e)) = self.downloads.as_ref().map(Downloads::clear) {
            log::warn!("downloaded update not deleted: {e}");
        }
    }

    pub fn pass_trial(&self, keep: Keep) {
        if let Some(installation) = &self.installation {
            installation.pass_trial(keep);
        }
    }

    pub fn forget_previous(&self) {
        if let Some(installation) = &self.installation {
            installation.forget_previous();
        }
    }

    pub fn start(&self) {
        let Some(installation) = &self.installation else { return };
        let Err(error) = installation.start() else { return };
        log::error!("the new version did not start: {error}");
        if self.restore().is_ok()
            && let Err(error) = installation.start()
        {
            log::error!("the previous version did not start: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::{Cursor, Read, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use minisign::KeyPair;
    use sha2::{Digest, Sha256};

    use super::super::signature::tests::{keys, sign};
    use super::*;

    const OLD: Version = Version::new(1, 2, 0);
    const NEW: Version = Version::new(1, 3, 0);

    struct Server {
        address: String,
        files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Server {
        fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
            let address = listener.local_addr().expect("the port").to_string();
            let files: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
            let asked: Arc<Mutex<Vec<String>>> = Arc::default();
            let (served, seen) = (files.clone(), asked.clone());
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else { return };
                    let mut request = vec![0; 8192];
                    let read = stream.read(&mut request).unwrap_or(0);
                    let request = String::from_utf8_lossy(&request[..read]).into_owned();
                    let path = request.split(' ').nth(1).unwrap_or_default().to_string();
                    seen.lock().expect("the requests").push(request);
                    let (status, body) = match served.lock().expect("the files").get(&path) {
                        Some(body) => ("200 OK", body.clone()),
                        None => ("404 Not Found", Vec::new()),
                    };
                    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = stream.write_all(&body);
                }
            });
            Self { address, files, asked }
        }

        fn put(&self, path: &str, body: impl Into<Vec<u8>>) {
            self.files.lock().expect("the files").insert(path.into(), body.into());
        }

        fn requests(&self) -> Vec<String> {
            self.asked.lock().expect("the requests").clone()
        }
    }

    struct Bench {
        folder: PathBuf,
        server: Server,
        keys: KeyPair,
        shop: Workshop,
        name: String,
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    fn zipped(name: &str, bytes: &[u8]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file(name, zip::write::SimpleFileOptions::default()).expect("a file");
        writer.write_all(bytes).expect("its bytes");
        writer.finish().expect("an archive").into_inner()
    }

    impl Bench {
        fn new(name: &str) -> Option<Self> {
            let folder = std::env::temp_dir().join(format!("workshop-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).expect("a temporary folder");
            let (server, keys) = (Server::start(), keys());
            let shop = Workshop {
                source: Source::of_arguments(&[format!("client.update.url=http://{}/latest", server.address)]),
                running: OLD,
                key: keys.pk.to_base64(),
                installation: Installation::current(PRIVATE_VARIABLES),
                downloads: Some(Downloads::inside(&folder)),
            };
            Some(Self { folder, server, keys, shop, name: source::archive_name(NEW)? })
        }

        fn publish(&self, version: &str, archive: &[u8], signature: &[u8], size: usize) {
            let digest: String = Sha256::digest(archive).iter().map(|byte| format!("{byte:02x}")).collect();
            let name = &self.name;
            let listing = format!(
                r#"{{"tag_name":"{version}","body":"notes","assets":[{{"name":"{name}","size":{size},"digest":"sha256:{digest}"}},{{"name":"{name}.minisig","size":1}}]}}"#
            );
            self.server.put("/latest", listing);
            self.server.put(&format!("/download/v{NEW}/{name}"), archive);
            self.server.put(&format!("/download/v{NEW}/{name}.minisig"), signature);
        }

        fn release(&self) -> Release {
            self.shop.look().expect("an answer").expect("a release")
        }

        fn download(&self) -> Result<(), Problem> {
            self.shop.download(&self.release(), |_| Progress::Continue)
        }

        fn is_empty(&self) -> bool {
            std::fs::read_dir(&self.folder).is_ok_and(|mut files| files.next().is_none())
        }
    }

    #[test]
    fn a_signed_archive_is_downloaded_and_kept() {
        let Some(bench) = Bench::new("signed") else { return };
        bench.publish("v1.3.0", b"archive", &sign(&bench.keys, &bench.name, b"archive"), 7);
        assert_eq!(bench.download(), Ok(()));
        assert_eq!(bench.shop.inspect().kept, Some(NEW));
        bench.shop.clear();
        assert!(bench.is_empty());
    }

    #[test]
    fn requests_say_nothing_about_the_user() {
        let Some(bench) = Bench::new("private") else { return };
        bench.publish("v1.3.0", b"archive", &sign(&bench.keys, &bench.name, b"archive"), 7);
        assert_eq!(bench.download(), Ok(()));
        let requests = bench.server.requests();
        assert_eq!(requests.len(), 3);
        for request in requests {
            let headers: Vec<String> = request
                .lines()
                .skip(1)
                .take_while(|line| !line.is_empty())
                .filter_map(|line| Some(line.split_once(':')?.0.to_ascii_lowercase()))
                .collect();
            assert!(
                headers.iter().all(|name| ["host", "user-agent", "accept", "accept-encoding", "connection"].contains(&name.as_str())),
                "{request}"
            );
            assert!(request.to_ascii_lowercase().contains("user-agent: client-updater\r\n"), "{request}");
        }
    }

    #[test]
    fn nothing_that_is_wrong_is_kept() {
        let Some(bench) = Bench::new("wrong") else { return };
        let good = sign(&bench.keys, &bench.name, b"archive");
        for (archive, signature, size, problem) in [
            (&b"archive"[..], sign(&keys(), &bench.name, b"archive"), 7, Problem::NotSigned),
            (b"archive", sign(&bench.keys, "older.zip", b"archive"), 7, Problem::NotSigned),
            (b"archive", b"nothing".to_vec(), 7, Problem::NotSigned),
            (b"another", good.clone(), 7, Problem::NotSigned),
            (b"archive", good.clone(), 8, Problem::Damaged),
            (b"archive", good.clone(), 6, Problem::Damaged),
        ] {
            bench.publish("v1.3.0", archive, &signature, size);
            assert_eq!(bench.download(), Err(problem));
            assert!(bench.is_empty());
        }
        bench.publish("v1.3.0", b"archive", &good, 7);
        let release = bench.release();
        bench.server.put(&format!("/download/v{NEW}/{}", bench.name), b"changed".to_vec());
        assert_eq!(bench.shop.download(&release, |_| Progress::Continue), Err(Problem::Damaged));
        assert!(bench.is_empty());
    }

    #[test]
    fn cancelling_leaves_nothing_behind() {
        let Some(bench) = Bench::new("cancel") else { return };
        bench.publish("v1.3.0", b"archive", &sign(&bench.keys, &bench.name, b"archive"), 7);
        let release = bench.release();
        for stop_at in [0, 100] {
            let report = |percent| if percent == stop_at { Progress::Cancel } else { Progress::Continue };
            assert!(bench.shop.download(&release, report).is_err());
            assert!(bench.is_empty());
        }
    }

    #[test]
    fn an_older_release_is_not_even_offered() {
        let Some(bench) = Bench::new("older") else { return };
        for version in ["v1.2.0", "v1.1.9", "v0.9.0"] {
            bench.publish(version, b"archive", b"", 7);
            assert_eq!(bench.shop.look(), Ok(None), "{version}");
        }
        assert_eq!(bench.shop.install(OLD), Err(Problem::AlreadyReplaced));
    }

    #[test]
    fn a_kept_archive_is_checked_again_before_it_is_opened() {
        let Some(bench) = Bench::new("again") else { return };
        let archive = zipped("other.exe", b"program");
        bench.publish("v1.3.0", &archive, &sign(&bench.keys, &bench.name, &archive), archive.len());
        assert_eq!(bench.download(), Ok(()));
        assert!(bench.shop.executable(NEW).is_err(), "it has no executable of the expected name");
        std::fs::write(bench.folder.join("update").join(&bench.name), b"changed").expect("a changed file");
        assert_eq!(bench.shop.executable(NEW), Err(Problem::NotSigned));
        bench.shop.clear();
        assert_eq!(bench.shop.executable(NEW), Err(Problem::Damaged));
    }
}
