use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assets::image::{Rgba, decode_png_premultiplied};
use platform::update::{Progress, Transfer, TransferError};
use plugin_host::{EXTENSION, Engine, LIST, ListedPicture, Package, PackedPicture, picture_size};

use super::super::record::Wants;
use super::super::shelf::Trust;
use super::listing::{self, Listing, Offer};
use super::source::{self, Source};
use crate::modules::client_plugins::opened::Opened;
use crate::releases::{self, signature};

const NOT_FOUND: u16 = 404;
const PART: &str = ".part";
const ABANDONED: Duration = Duration::from_secs(60 * 60);

/// Why something was not done, for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Network,
    /// There is no list yet.
    NotOpen,
    NotSigned,
    Older,
    Damaged,
    Files,
}

impl From<TransferError> for Problem {
    fn from(error: TransferError) -> Self {
        log::info!("plugins: {error}");
        match error {
            TransferError::TooLarge { .. } => Self::Damaged,
            _ => Self::Network,
        }
    }
}

/// A plugin that is whole and beside its place, waiting for its name.
#[derive(Debug, PartialEq, Eq)]
pub struct Fetched {
    pub id: String,
    pub wants: Wants,
    part: PathBuf,
}

impl Fetched {
    /// Leaves a plugin beside the others with a name the client does not load.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn keep(id: &str, wants: Wants, bytes: &[u8], folder: &Path) -> Result<Self, Problem> {
        let part = folder.join(format!("{id}.{EXTENSION}.{}{PART}", std::process::id()));
        let fetched = Self { id: id.to_owned(), wants, part };
        sweep(folder);
        fs::create_dir_all(folder).and_then(|()| fs::write(&fetched.part, bytes)).map_err(|e| {
            log::warn!("plugin {id} is not kept: {e}");
            fetched.discard();
            Problem::Files
        })?;
        Ok(fetched)
    }

    /// Puts it in its place in one go.
    ///
    /// # Errors
    /// When the file cannot be written there. What was downloaded is deleted.
    pub fn place(&self, path: &Path) -> Result<(), Problem> {
        fs::rename(&self.part, path).map_err(|e| {
            log::warn!("plugin {} is not installed: {e}", self.id);
            self.discard();
            Problem::Files
        })
    }

    pub fn discard(&self) {
        let _ = fs::remove_file(&self.part);
    }
}

fn missing_list(error: TransferError) -> Problem {
    if matches!(error, TransferError::Status(NOT_FOUND)) { Problem::NotOpen } else { error.into() }
}

/// Gets the list. It counts when it is signed and is not older than the last one seen.
///
/// # Errors
/// When it does not arrive or cannot be trusted.
pub fn look(source: &Source, seen: u64) -> Result<Listing, Problem> {
    let transfer = Transfer::new(source.reach);
    let go_on = |_| Progress::Continue;
    let signature =
        transfer.fetch(&source.file(&releases::signature_name(LIST)), releases::LARGEST_SIGNATURE, go_on).map_err(missing_list)?;
    let list = transfer.fetch(&source.file(LIST), source::LARGEST_LIST, go_on)?;
    let comment = signature::comment(&source.key, &list, &signature).map_err(|_| Problem::NotSigned)?;
    let edition = listing::edition(&comment).ok_or(Problem::NotSigned)?;
    if edition < seen {
        return Err(Problem::Older);
    }
    listing::read(edition, &list).ok_or(Problem::Damaged)
}

/// Whether a program is the plugin the player was shown and wants nothing else.
fn is_offered(offer: &Offer, id: &str, wants: &Wants) -> bool {
    id == offer.about.id && wants.beyond(&offer.wants()).is_empty()
}

fn damaged(error: impl std::fmt::Display) -> Problem {
    log::warn!("a plugin of the list is not used: {error}");
    Problem::Damaged
}

/// Checks that the bytes are the plugin of the list and nothing else.
fn inspect(offer: &Offer, bytes: &[u8]) -> Result<(), Problem> {
    if bytes.len() != offer.size || !signature::has_hash(bytes, &offer.sha256) {
        return Err(Problem::Damaged);
    }
    let opened = Opened::new(&Engine::default(), Package::from_bytes(bytes), Trust::OfThePlayer);
    let Opened { package, machine, .. } = opened.map_err(damaged)?;
    let wants = Wants { permissions: machine.permissions().to_vec(), hosts: package.about.hosts().to_vec() };
    if is_offered(offer, &package.about.id, &wants) { Ok(()) } else { Err(Problem::Damaged) }
}

/// Deletes what other downloads left half done.
fn sweep(folder: &Path) {
    for entry in folder.read_dir().into_iter().flatten().flatten() {
        let is_download = |name: &str| name.ends_with(PART) && name.contains(&format!(".{EXTENSION}."));
        let is_ours = entry.file_name().to_str().is_some_and(|name| is_download(name) || platform::files::is_part(name));
        let age = entry.metadata().and_then(|data| data.modified()).ok().and_then(|at| at.elapsed().ok());
        if is_ours && age.is_some_and(|age| age > ABANDONED) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Downloads a plugin of the list and leaves it beside the others with a name the client does not load.
///
/// # Errors
/// When it does not arrive, is not the one of the list or cannot be written.
pub fn fetch(source: &Source, offer: &Offer, folder: &Path) -> Result<Fetched, Problem> {
    let bytes = Transfer::new(source.reach).fetch(&source.file(&offer.file), offer.size, |_| Progress::Continue)?;
    inspect(offer, &bytes)?;
    Fetched::keep(&offer.about.id, offer.wants(), &bytes, folder)
}

/// Opens a picture that is inside of the file of a plugin.
///
/// # Errors
/// When the file is not there any more or has another one.
pub fn packed_picture(file: &Path, picture: &PackedPicture) -> Result<Rgba, Problem> {
    let bytes = fs::read(file).map_err(damaged)?;
    let png = Package::picture(&bytes, &picture.name).map_err(damaged)?;
    if picture_size(&png) != Ok((picture.width, picture.height)) {
        return Err(Problem::Damaged);
    }
    decode_png_premultiplied(&png).map_err(damaged)
}

/// Downloads a picture of the list and opens it, once it is known to be that one and not too large.
///
/// # Errors
/// When it does not arrive or is not the one of the list.
pub fn picture(source: &Source, picture: &ListedPicture) -> Result<Rgba, Problem> {
    let bytes = Transfer::new(source.reach).fetch(&source.file(&picture.file), picture.size, |_| Progress::Continue)?;
    let is_listed = bytes.len() == picture.size && signature::has_hash(&bytes, &picture.sha256);
    if !is_listed || picture_size(&bytes) != Ok((picture.width, picture.height)) {
        return Err(Problem::Damaged);
    }
    decode_png_premultiplied(&bytes).map_err(damaged)
}

#[cfg(test)]
mod tests {
    use minisign::KeyPair;
    use plugins::permission::Permission;
    use sha2::{Digest, Sha256};

    use super::super::listing::tests::{index, listed};
    use super::*;
    use crate::imaging::picture_file::encode;
    use crate::releases::testing::{Server, keys, sign};

    struct Bench {
        server: Server,
        keys: KeyPair,
        source: Source,
    }

    impl Bench {
        fn new() -> Self {
            let (server, keys) = (Server::start(), keys());
            let arguments =
                [format!("client.plugins.url=http://{}", server.address), format!("client.plugins.key={}", keys.pk.to_base64())];
            Self { source: Source::of_arguments(&arguments), server, keys }
        }

        fn publish(&self, edition: u64, list: &[u8]) {
            self.server.put("/index.json", list);
            self.server.put("/index.json.minisig", sign(&self.keys, &format!("plugins {edition}"), list));
        }
    }

    #[test]
    fn a_signed_list_arrives_and_nothing_is_said_about_the_player() {
        let bench = Bench::new();
        bench.publish(4, &index(&[listed("night-light", "", b"bytes")]));
        let list = look(&bench.source, 4).expect("the list");
        assert_eq!((list.edition, list.offers.len()), (4, 1));
        let requests = bench.server.requests();
        assert_eq!(requests.len(), 2);
        for request in requests {
            assert!(!request.to_lowercase().contains("cookie") && !request.contains('?'), "{request}");
        }
    }

    #[test]
    fn a_list_with_the_signature_of_another_is_refused() {
        let bench = Bench::new();
        let list = index(&[]);
        bench.server.put("/index.json", list.clone());
        bench.server.put("/index.json.minisig", sign(&keys(), "plugins 9", &list));
        assert_eq!(look(&bench.source, 0), Err(Problem::NotSigned));
        bench.publish(9, &list);
        bench.server.put("/index.json", index(&[listed("night-light", "", b"x")]));
        assert_eq!(look(&bench.source, 0), Err(Problem::NotSigned), "changed after it was signed");
        bench.server.put("/index.json", list.clone());
        bench.server.put("/index.json.minisig", sign(&bench.keys, "rustbbo-v1.0.0-windows-x64.zip", &list));
        assert_eq!(look(&bench.source, 0), Err(Problem::NotSigned), "signed for something else");
    }

    #[test]
    fn a_list_older_than_the_last_one_seen_is_refused() {
        let bench = Bench::new();
        bench.publish(4, &index(&[]));
        assert_eq!(look(&bench.source, 5), Err(Problem::Older));
        assert!(look(&bench.source, 4).is_ok() && look(&bench.source, 0).is_ok());
    }

    #[test]
    fn without_a_list_there_is_a_reason() {
        let bench = Bench::new();
        assert_eq!(look(&bench.source, 0), Err(Problem::NotOpen), "nothing is published yet");
        let nobody = Source::of_arguments(&["client.plugins.url=http://127.0.0.1:1".into(), "client.plugins.key=k".into()]);
        assert_eq!(look(&nobody, 0), Err(Problem::Network));
    }

    #[test]
    fn a_program_that_wants_more_than_the_player_was_told_is_refused() {
        let offers = listing::read(1, &index(&[listed("night-light", r#""speak":{}"#, b"x")])).expect("a list").offers;
        let wants = |permissions: &[Permission], hosts: &[&str]| Wants {
            permissions: permissions.to_vec(),
            hosts: hosts.iter().map(|&host| host.into()).collect(),
        };
        assert!(is_offered(&offers[0], "night-light", &wants(&[Permission::Speak], &[])));
        assert!(is_offered(&offers[0], "night-light", &wants(&[], &[])));
        assert!(!is_offered(&offers[0], "night-light", &wants(&[Permission::Speak, Permission::Walk], &[])));
        assert!(!is_offered(&offers[0], "night-light", &wants(&[Permission::Speak], &["example.com"])));
        assert!(!is_offered(&offers[0], "bell", &wants(&[], &[])));
    }

    #[test]
    fn a_picture_is_opened_only_when_it_is_the_one_of_the_list() {
        let bench = Bench::new();
        let png = encode(&Rgba { width: 2, height: 1, pixels: vec![255; 8] }).expect("a picture");
        let sha256: String = Sha256::digest(&png).iter().map(|byte| format!("{byte:02x}")).collect();
        let listed = ListedPicture { file: "night-light.1.png".into(), size: png.len(), sha256, width: 2, height: 1 };
        assert_eq!(picture(&bench.source, &listed), Err(Problem::Network));
        bench.server.put("/night-light.1.png", png);
        assert_eq!(picture(&bench.source, &listed).map(|image| (image.width, image.height)), Ok((2, 1)));
        assert_eq!(picture(&bench.source, &ListedPicture { width: 3, ..listed.clone() }), Err(Problem::Damaged));
        assert_eq!(picture(&bench.source, &ListedPicture { sha256: String::new(), ..listed }), Err(Problem::Damaged));
    }

    #[test]
    fn a_file_that_is_not_the_one_of_the_list_is_not_kept() {
        let bench = Bench::new();
        let folder = std::env::temp_dir().join(format!("plugin-counter-{}", std::process::id()));
        let offers = listing::read(1, &index(&[listed("night-light", "", b"good!")])).expect("a list").offers;
        for bytes in [&b"evil!"[..], b"short", b"much longer than the list says"] {
            bench.server.put("/night-light.plugin", bytes);
            assert_eq!(fetch(&bench.source, &offers[0], &folder), Err(Problem::Damaged));
        }
        bench.server.put("/night-light.plugin", b"good!");
        assert_eq!(fetch(&bench.source, &offers[0], &folder), Err(Problem::Damaged), "the right bytes, but not a plugin");
        assert!(!folder.exists());
    }
}
