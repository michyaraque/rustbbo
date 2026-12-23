use jiff::civil::Date;
use platform::update::Version;
use plugin_host::{
    About, EXTENSION, Index, LARGEST_FILE, LARGEST_PICTURE, LIST_FORMAT, Listed, ListedPicture, MOST_PICTURES, picture_name,
};
use plugins::permission::Permission;
use serde::Deserialize;
use serde_json::Value;

use super::super::record::Wants;

const COMMENT: &str = "plugins ";

/// Whether this client can run a plugin of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Fits,
    NeedsAnotherClient,
}

/// A plugin of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub about: About,
    pub permissions: Vec<Permission>,
    pub file: String,
    pub size: usize,
    pub sha256: String,
    /// The day this version was published.
    pub published: Option<Date>,
    pub icon: Option<Vec<u8>>,
    pub pictures: Vec<ListedPicture>,
    pub fit: Fit,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    pub edition: u64,
    pub offers: Vec<Offer>,
}

/// Whether a picture of the list is the one with this number of a plugin.
fn is_of(picture: &ListedPicture, id: &str, number: usize) -> bool {
    picture.file == picture_name(id, number) && (1..=LARGEST_PICTURE).contains(&picture.size)
}

fn bytes_of(hex: &str) -> Option<Vec<u8>> {
    let digits = hex.as_bytes().as_chunks::<2>();
    let bytes = digits.0.iter().map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok());
    bytes.collect::<Option<Vec<u8>>>().filter(|_| digits.1.is_empty())
}

impl Offer {
    pub fn wants(&self) -> Wants {
        Wants { permissions: self.permissions.clone(), hosts: self.about.hosts().to_vec() }
    }

    pub fn version(&self) -> Option<Version> {
        self.about.version.parse().ok()
    }

    fn of(listed: Value) -> Option<Self> {
        let Listed { about, api, additions, file, size, sha256, published, picture, pictures } = Listed::deserialize(listed).ok()?;
        let is_told = about.check().is_ok() && !about.authors.is_empty();
        if !is_told || file != format!("{}.{EXTENSION}", about.id) || !(1..=LARGEST_FILE).contains(&size) {
            return None;
        }
        let known: Vec<Permission> =
            Permission::ALL.iter().copied().filter(|permission| about.permissions.contains_key(permission.name())).collect();
        let is_ahead = additions > plugins::ADDITIONS;
        let is_understood = api == plugins::API && !is_ahead && known.len() == about.permissions.len();
        let own = pictures.into_iter().take(MOST_PICTURES).enumerate();
        Some(Self {
            pictures: own.filter(|(at, picture)| is_of(picture, &about.id, at + 1)).map(|(_, picture)| picture).collect(),
            about,
            permissions: known,
            file,
            size,
            sha256,
            published: published.and_then(|day| day.parse().ok()),
            icon: picture.as_deref().and_then(bytes_of),
            fit: if is_understood { Fit::Fits } else { Fit::NeedsAnotherClient },
        })
    }
}

/// The number of the list, which grows with every one that is published. It is in the signature.
pub fn edition(comment: &str) -> Option<u64> {
    comment.strip_prefix(COMMENT)?.parse().ok()
}

/// Reads a list that is already trusted. What this client does not understand is left out.
pub fn read(edition: u64, bytes: &[u8]) -> Option<Listing> {
    let index: Index<Value> = serde_json::from_slice(bytes).ok()?;
    let mut offers: Vec<Offer> = index.plugins.into_iter().filter_map(Offer::of).collect();
    offers.sort_by(|a, b| a.about.id.cmp(&b.about.id));
    offers.dedup_by(|a, b| a.about.id == b.about.id);
    (index.format == LIST_FORMAT).then_some(Listing { edition, offers })
}

#[cfg(test)]
pub mod tests {
    use sha2::{Digest, Sha256};

    use super::*;

    /// `permissions` is what is inside of its table: `"walk":{}`.
    pub fn listed(id: &str, permissions: &str, bytes: &[u8]) -> String {
        let sha256: String = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
        format!(
            r#"{{"id":"{id}","version":"1.2.0","name":{{"en":"Night light"}},"description":{{}},"authors":["Pip"],"icon":null,
            "api":{},"permissions":{{{permissions}}},"file":"{id}.plugin","size":{},"sha256":"{sha256}"}}"#,
            plugins::API,
            bytes.len()
        )
    }

    pub fn index(plugins: &[String]) -> Vec<u8> {
        format!(r#"{{"format":1,"plugins":[{}]}}"#, plugins.join(",")).into_bytes()
    }

    #[test]
    fn the_list_is_read_with_what_the_index_writes() {
        let list = read(3, &index(&[listed("night-light", r#""speak":{}"#, b"bytes")])).expect("a list");
        let [offer] = list.offers.as_slice() else { panic!("{list:?}") };
        assert_eq!(
            (offer.about.id.as_str(), offer.permissions.as_slice(), offer.fit),
            ("night-light", &[Permission::Speak][..], Fit::Fits)
        );
        assert_eq!((offer.version(), offer.size), (Some(Version::new(1, 2, 0)), 5));
    }

    #[test]
    fn the_picture_comes_with_the_list() {
        assert_eq!(bytes_of("0aFF"), Some(vec![10, 255]));
        assert_eq!((bytes_of("0a1"), bytes_of("zz"), bytes_of("")), (None, None, Some(Vec::new())));
    }

    #[test]
    fn a_plugin_for_another_client_is_shown_but_not_offered() {
        let list = read(1, &index(&[listed("night-light", r#""read_minds":{}"#, b"x")])).expect("a list");
        assert_eq!(list.offers[0].fit, Fit::NeedsAnotherClient);
        let later = listed("night-light", "", b"x").replace(&format!("\"api\":{}", plugins::API), "\"api\":9999");
        assert_eq!(read(1, &index(&[later])).expect("a list").offers[0].fit, Fit::NeedsAnotherClient);
    }

    #[test]
    fn a_plugin_built_with_more_than_this_client_has_waits_for_a_newer_one() {
        let fit = |additions: &str| {
            let plugin = listed("night-light", "", b"x").replace("\"permissions\"", &format!("{additions}\"permissions\""));
            read(1, &index(&[plugin])).expect("a list").offers[0].fit
        };
        assert_eq!(fit(""), Fit::Fits, "a list that does not say it asks for nothing new");
        assert_eq!(fit(&format!("\"additions\":{},", plugins::ADDITIONS)), Fit::Fits);
        assert_eq!(fit(&format!("\"additions\":{},", plugins::ADDITIONS + 1)), Fit::NeedsAnotherClient);
    }

    #[test]
    fn one_that_does_not_say_who_made_it_is_not_shown() {
        for authors in ["[]", r#"["pip@example.com"]"#, "[\"Pip\\u202e\"]"] {
            let plugin = listed("night-light", "", b"x").replace(r#"["Pip"]"#, authors);
            assert_eq!(read(1, &index(&[plugin])).expect("a list").offers, [], "{authors}");
        }
    }

    #[test]
    fn its_day_and_its_pictures_come_with_it() {
        let picture = |file: &str| format!(r#"{{"file":"{file}","size":9,"sha256":"","width":20,"height":10}}"#);
        let more = |day: &str, pictures: &[String]| {
            let more = format!(r#""published":"{day}","pictures":[{}],"permissions""#, pictures.join(","));
            let plugin = listed("night-light", "", b"x").replace("\"permissions\"", &more);
            read(1, &index(&[plugin])).expect("a list").offers.remove(0)
        };
        let offer = more("2001-09-09", &[picture("night-light.1.png"), picture("bell.1.png"), picture("night-light.3.png")]);
        assert_eq!(offer.published, Some(jiff::civil::date(2001, 9, 9)));
        assert_eq!(
            offer.pictures.iter().map(|picture| picture.file.as_str()).collect::<Vec<_>>(),
            ["night-light.1.png", "night-light.3.png"]
        );
        assert_eq!(more("yesterday", &[]).published, None);
    }

    #[test]
    fn names_that_lead_somewhere_else_are_left_out() {
        let bad = [listed("../up", "", b"x"), listed("a", "", b"x").replace("a.plugin", "../a.plugin"), listed("b", "", b""), "7".into()];
        assert_eq!(read(1, &index(&bad)).expect("a list").offers, []);
        assert_eq!(read(1, br#"{"format":2,"plugins":[]}"#), None);
        assert_eq!(read(1, b"no"), None);
    }

    #[test]
    fn the_number_of_the_list_comes_from_its_signature() {
        assert_eq!((edition("plugins 42"), edition("plugins"), edition("42"), edition("plugins -1")), (Some(42), None, None, None));
    }
}
