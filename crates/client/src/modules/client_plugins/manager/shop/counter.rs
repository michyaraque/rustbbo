use std::path::{Path, PathBuf};
use std::time::Duration;

use assets::image::{Rgba, decode_png_premultiplied};
use platform::clock::{self, SystemTime};
use platform::folder;
use platform::update::{Transfer, TransferError};
use plugin_host::{EXTENSION, Engine, LIST, ListedPicture, Package, PackedPicture, picture_size};

use super::super::record::Wants;
use super::super::shelf::Trust;
use super::listing::{self, Listing, Offer};
use super::source::{self, Source};
use crate::modules::client_plugins::opened::Opened;
use crate::modules::client_plugins::store;
use crate::releases::{self, signature};

const NOT_FOUND: u16 = 404;
const PART: &str = ".part";
const ABANDONED: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Network,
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

#[derive(Debug, PartialEq, Eq)]
pub struct Fetched {
    pub id: String,
    pub wants: Wants,
    part: PathBuf,
}

impl Fetched {
    pub async fn keep(id: &str, wants: Wants, bytes: &[u8], folder: &Path) -> Result<Self, Problem> {
        let part = folder.join(format!("{id}.{EXTENSION}.{}{PART}", clock::unix_millis()));
        let fetched = Self { id: id.to_owned(), wants, part };
        sweep(folder).await;
        if let Err(e) = folder::write(&fetched.part, bytes).await {
            log::warn!("plugin {id} is not kept: {e}");
            fetched.discard().await;
            return Err(Problem::Files);
        }
        Ok(fetched)
    }

    pub async fn place(&self, path: &Path) -> Result<(), Problem> {
        if let Err(e) = folder::rename(&self.part, path).await {
            log::warn!("plugin {} is not installed: {e}", self.id);
            self.discard().await;
            return Err(Problem::Files);
        }
        Ok(())
    }

    pub async fn discard(&self) {
        let _ = folder::remove(&self.part).await;
    }
}

fn missing_list(error: TransferError) -> Problem {
    if matches!(error, TransferError::Status(NOT_FOUND)) { Problem::NotOpen } else { error.into() }
}

pub async fn look(source: &Source, seen: u64) -> Result<Listing, Problem> {
    let transfer = Transfer::new(source.reach);
    let signature = transfer.get(&source.file(&releases::signature_name(LIST)), releases::LARGEST_SIGNATURE).await.map_err(missing_list)?;
    let list = transfer.get(&source.file(LIST), source::LARGEST_LIST).await?;
    let comment = signature::comment(&source.key, &list, &signature).map_err(|_| Problem::NotSigned)?;
    let edition = listing::edition(&comment).ok_or(Problem::NotSigned)?;
    if edition < seen {
        return Err(Problem::Older);
    }
    listing::read(edition, &list).ok_or(Problem::Damaged)
}

fn is_offered(offer: &Offer, id: &str, wants: &Wants) -> bool {
    id == offer.about.id && wants.beyond(&offer.wants()).is_empty()
}

fn damaged(error: impl std::fmt::Display) -> Problem {
    log::warn!("a plugin of the list is not used: {error}");
    Problem::Damaged
}

fn inspect(offer: &Offer, bytes: &[u8]) -> Result<(), Problem> {
    if bytes.len() != offer.size || !signature::has_hash(bytes, &offer.sha256) {
        return Err(Problem::Damaged);
    }
    let opened = Opened::new(&Engine::default(), Package::from_bytes(bytes), Trust::OfThePlayer);
    let Opened { package, machine, .. } = opened.map_err(damaged)?;
    let wants = Wants::of(machine.permissions().to_vec(), &package.about);
    if is_offered(offer, &package.about.id, &wants) { Ok(()) } else { Err(Problem::Damaged) }
}

async fn sweep(folder: &Path) {
    for entry in folder::list(folder).await.unwrap_or_default() {
        let is_download = |name: &str| name.ends_with(PART) && name.contains(&format!(".{EXTENSION}."));
        let is_ours =
            entry.path.file_name().and_then(|name| name.to_str()).is_some_and(|name| is_download(name) || platform::files::is_part(name));
        let age = SystemTime::now().duration_since(entry.changed);
        if is_ours && age.is_ok_and(|age| age > ABANDONED) {
            let _ = folder::remove(&entry.path).await;
        }
    }
}

pub async fn fetch(source: &Source, offer: &Offer, folder: &Path) -> Result<Fetched, Problem> {
    let bytes = Transfer::new(source.reach).get(&source.file(&offer.file), offer.size).await?;
    inspect(offer, &bytes)?;
    Fetched::keep(&offer.about.id, offer.wants(), &bytes, folder).await
}

pub async fn packed_picture(file: &Path, picture: &PackedPicture) -> Result<Rgba, Problem> {
    let bytes = store::bytes_of(file).await.map_err(damaged)?;
    let png = Package::picture(&bytes, &picture.name).map_err(damaged)?;
    if picture_size(&png) != Ok((picture.width, picture.height)) {
        return Err(Problem::Damaged);
    }
    decode_png_premultiplied(&png).map_err(damaged)
}

pub async fn picture(source: &Source, picture: &ListedPicture) -> Result<Rgba, Problem> {
    let bytes = Transfer::new(source.picture_reach).get(&source.picture(&picture.file), picture.size).await?;
    let is_listed = bytes.len() == picture.size && signature::has_hash(&bytes, &picture.sha256);
    if !is_listed || picture_size(&bytes) != Ok((picture.width, picture.height)) {
        return Err(Problem::Damaged);
    }
    decode_png_premultiplied(&bytes).map_err(damaged)
}

#[cfg(test)]
mod tests {
    use minisign::KeyPair;
    use platform::task::block_on;
    use plugins::permission::Permission;
    use plugins::requests::Network;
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
        let list = block_on(look(&bench.source, 4)).expect("the list");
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
        assert_eq!(block_on(look(&bench.source, 0)), Err(Problem::NotSigned));
        bench.publish(9, &list);
        bench.server.put("/index.json", index(&[listed("night-light", "", b"x")]));
        assert_eq!(block_on(look(&bench.source, 0)), Err(Problem::NotSigned), "changed after it was signed");
        bench.server.put("/index.json", list.clone());
        bench.server.put("/index.json.minisig", sign(&bench.keys, "rustbbo-v1.0.0-windows-x64.zip", &list));
        assert_eq!(block_on(look(&bench.source, 0)), Err(Problem::NotSigned), "signed for something else");
    }

    #[test]
    fn a_list_older_than_the_last_one_seen_is_refused() {
        let bench = Bench::new();
        bench.publish(4, &index(&[]));
        assert_eq!(block_on(look(&bench.source, 5)), Err(Problem::Older));
        assert!(block_on(look(&bench.source, 4)).is_ok() && block_on(look(&bench.source, 0)).is_ok());
    }

    #[test]
    fn without_a_list_there_is_a_reason() {
        let bench = Bench::new();
        assert_eq!(block_on(look(&bench.source, 0)), Err(Problem::NotOpen), "nothing is published yet");
        let nobody = Source::of_arguments(&["client.plugins.url=http://127.0.0.1:1".into(), "client.plugins.key=k".into()]);
        assert_eq!(block_on(look(&nobody, 0)), Err(Problem::Network));
    }

    #[test]
    fn a_program_that_wants_more_than_the_player_was_told_is_refused() {
        let offers = listing::read(1, &index(&[listed("night-light", r#""speak":{}"#, b"x")])).expect("a list").offers;
        let wants = |permissions: &[Permission], hosts: &[&str]| Wants {
            permissions: permissions.to_vec(),
            network: Network::declared(hosts.iter().map(|&host| host.into()).collect(), Vec::new(), Vec::new()),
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
        assert_eq!(block_on(picture(&bench.source, &listed)), Err(Problem::Network));
        bench.server.put("/night-light.1.png", png);
        assert_eq!(block_on(picture(&bench.source, &listed)).map(|image| (image.width, image.height)), Ok((2, 1)));
        assert_eq!(block_on(picture(&bench.source, &ListedPicture { width: 3, ..listed.clone() })), Err(Problem::Damaged));
        assert_eq!(block_on(picture(&bench.source, &ListedPicture { sha256: String::new(), ..listed })), Err(Problem::Damaged));
    }

    #[test]
    fn a_file_that_is_not_the_one_of_the_list_is_not_kept() {
        let bench = Bench::new();
        let folder = std::env::temp_dir().join(format!("plugin-counter-{}", std::process::id()));
        let offers = listing::read(1, &index(&[listed("night-light", "", b"good!")])).expect("a list").offers;
        for bytes in [&b"evil!"[..], b"short", b"much longer than the list says"] {
            bench.server.put("/night-light.plugin", bytes);
            assert_eq!(block_on(fetch(&bench.source, &offers[0], &folder)), Err(Problem::Damaged));
        }
        bench.server.put("/night-light.plugin", b"good!");
        assert_eq!(block_on(fetch(&bench.source, &offers[0], &folder)), Err(Problem::Damaged), "the right bytes, but not a plugin");
        assert!(!folder.exists());
    }
}
