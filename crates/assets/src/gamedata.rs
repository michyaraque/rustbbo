use std::borrow::Cow;

use ahash::AHashMap;
use serde::Deserialize;

use crate::aliases::ObjectAliases;
use crate::fetch::{FetchError, Http};
use crate::pets::{self, PetTypes};
use crate::replacements::{Replacements, Values};

#[derive(Debug, Clone, Default)]
pub struct Variables {
    map: AHashMap<Box<str>, Box<str>>,
    replaced: Replacements,
}

impl Variables {
    pub fn parse(text: &str) -> Self {
        let mut v = Self::default();
        v.extend(text);
        v
    }

    pub fn extend(&mut self, text: &str) {
        for line in text.lines() {
            let line = line.trim_start_matches('\u{feff}');
            if line.starts_with('#') {
                continue;
            }
            if let Some((k, val)) = line.split_once('=') {
                self.map.insert(k.trim().into(), val.trim_end_matches('\r').into());
            }
        }
        self.map.shrink_to_fit();
    }

    pub fn localization(text: &str) -> Self {
        let mut v = Self::default();
        for line in text.lines() {
            let line = line.trim_start_matches('\u{feff}');
            if line.starts_with('#') {
                continue;
            }
            if let Some((k, val)) = line.split_once('=') {
                let (key, value) = (k.trim(), val.trim().replace("\\n", "\n"));
                if !key.is_empty() && !value.is_empty() {
                    v.map.insert(key.into(), value.into());
                }
            }
        }
        v.map.shrink_to_fit();
        v
    }

    pub fn merge_localization(&mut self, text: &str) {
        self.map.extend(Self::localization(text).map);
        self.map.shrink_to_fit();
    }

    pub fn fill_missing(&mut self, text: &str) {
        let mut defaults = Self::localization(text);
        for (k, v) in defaults.map.drain() {
            self.map.entry(k).or_insert(v);
        }
        self.map.shrink_to_fit();
    }

    pub fn raw(&self, key: &str) -> Option<Cow<'_, str>> {
        self.replaced.find(key).map(Cow::Owned).or_else(|| self.map.get(key).map(|v| Cow::Borrowed(&**v)))
    }

    pub fn replace(&self, values: Values) -> bool {
        self.replaced.put(values)
    }

    pub fn own_values(&self) -> impl Iterator<Item = &str> {
        self.map.values().map(|value| &**value)
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.raw(key).map(|v| self.interpolate(&v, 0))
    }

    pub fn with_prefix<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.map.iter().filter_map(move |(key, value)| Some((key.strip_prefix(prefix)?, &**value)))
    }

    pub fn boolean(&self, key: &str) -> bool {
        self.raw(key).is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    }

    pub fn expand(&self, value: &str) -> String {
        self.interpolate(value, 0)
    }

    pub fn set(&mut self, key: &str, value: &str) {
        self.map.insert(key.into(), value.into());
    }

    fn interpolate(&self, value: &str, depth: u8) -> String {
        if depth > 8 || !value.contains("${") {
            return value.to_string();
        }
        let mut out = String::with_capacity(value.len());
        let mut rest = value;
        while let Some(start) = rest.find("${") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            match after.find('}') {
                Some(end) => {
                    let key = &after[..end];
                    match self.raw(key) {
                        Some(v) => out.push_str(&self.interpolate(&v, depth + 1)),
                        None => out.push_str(&rest[start..start + 3 + end]),
                    }
                    rest = &after[end + 1..];
                }
                None => {
                    out.push_str(&rest[start..]);
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        out
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

#[derive(Debug, Deserialize)]
struct HashEntry {
    name: String,
    url: String,
    hash: String,
}

#[derive(Debug, Deserialize)]
struct Hashes {
    hashes: Vec<HashEntry>,
}

pub fn resources(hashes2: &str) -> Result<AHashMap<String, String>, serde_json::Error> {
    let h: Hashes = serde_json::from_str(hashes2)?;
    Ok(h.hashes.into_iter().map(|e| (e.name, format!("{}/{}", e.url.trim_end_matches('/'), e.hash))).collect())
}

#[derive(Debug, Clone, Deserialize)]
pub struct FurniType {
    pub id: i32,
    pub classname: Box<str>,
    #[serde(default)]
    pub revision: u32,
    #[serde(default = "one")]
    pub xdim: u8,
    #[serde(default = "one")]
    pub ydim: u8,
    #[serde(default)]
    pub cansiton: bool,
    #[serde(default)]
    pub canlayon: bool,
    #[serde(default)]
    pub canstandon: bool,
    #[serde(default)]
    pub height: f64,
    #[serde(default, deserialize_with = "text")]
    pub name: Box<str>,
    #[serde(default, deserialize_with = "text")]
    pub description: Box<str>,
    #[serde(default = "no_offer", rename = "offerid")]
    pub offer_id: i32,
    #[serde(default = "no_offer", rename = "rentofferid")]
    pub rent_offer_id: i32,
    #[serde(default = "no_offer", rename = "bcofferid")]
    pub bc_offer_id: i32,
    #[serde(default)]
    pub buyout: bool,
    #[serde(default, rename = "rentbuyout")]
    pub rent_buyout: bool,
    #[serde(default, rename = "bc")]
    pub builders_club: bool,
    #[serde(default, rename = "excludeddynamic")]
    pub excluded_dynamic: bool,
    #[serde(default, deserialize_with = "text")]
    pub category: Box<str>,
    #[serde(default)]
    pub canputstuffon: bool,
    #[serde(default, deserialize_with = "text")]
    pub furniline: Box<str>,
    #[serde(default, deserialize_with = "text")]
    pub environment: Box<str>,
    #[serde(default = "yes")]
    pub tradeable: bool,
    #[serde(default, rename = "partcolors", deserialize_with = "part_colors")]
    pub colors: Box<[u32]>,
    #[serde(default, rename = "specialtype")]
    pub special_type: i32,
    #[serde(default, rename = "customparams", deserialize_with = "text")]
    pub custom_params: Box<str>,
    #[serde(default, rename = "canrelink")]
    pub can_relink: bool,
}

pub const NO_OFFER: i32 = -1;
const POSTER: &str = "poster";

fn no_offer() -> i32 {
    NO_OFFER
}

fn text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Box<str>, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default().into_boxed_str())
}

fn yes() -> bool {
    true
}

fn part_colors<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Box<[u32]>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(d)?;
    let color = value.as_ref().and_then(|v| v.get("color"));
    let list = match color {
        Some(serde_json::Value::Array(items)) => items.iter().filter_map(serde_json::Value::as_str).collect(),
        Some(serde_json::Value::String(one)) => vec![one.as_str()],
        _ => Vec::new(),
    };
    Ok(list.into_iter().filter_map(|c| u32::from_str_radix(c.trim().trim_start_matches('#'), 16).ok()).collect())
}

fn one() -> u8 {
    1
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    Many(Vec<FurniType>),
    One(FurniType),
}

#[derive(Debug, Deserialize)]
struct TypeList {
    furnitype: OneOrMany,
}

#[derive(Debug, Deserialize)]
struct FurnidataJson {
    roomitemtypes: Option<TypeList>,
    wallitemtypes: Option<TypeList>,
}

const FURNIDATA: &str = "furnidata";

#[derive(Debug, Clone, Default)]
pub struct Furnidata {
    floor: AHashMap<i32, FurniType>,
    wall: AHashMap<i32, FurniType>,
    revisions: AHashMap<Box<str>, u32>,
}

impl Furnidata {
    pub fn parse(json: &[u8]) -> Result<Self, serde_json::Error> {
        let raw: FurnidataJson = serde_json::from_slice(json)?;
        let list = |t: Option<TypeList>| match t.map(|t| t.furnitype) {
            Some(OneOrMany::Many(v)) => v,
            Some(OneOrMany::One(f)) => vec![f],
            None => Vec::new(),
        };
        let mut data = Self::default();
        for (types, target) in [(list(raw.roomitemtypes), &mut data.floor), (list(raw.wallitemtypes), &mut data.wall)] {
            for f in types {
                let base = base_class(&f.classname);
                let rev = data.revisions.entry(base.into()).or_default();
                *rev = (*rev).max(f.revision);
                target.insert(f.id, f);
            }
        }
        data.floor.shrink_to_fit();
        data.wall.shrink_to_fit();
        Ok(data)
    }

    pub fn rename_like(&mut self, other: &Self) {
        for (own, others) in [(&mut self.floor, &other.floor), (&mut self.wall, &other.wall)] {
            let names: AHashMap<&str, &str> = others.values().map(|kind| (&*kind.classname, &*kind.name)).collect();
            for kind in own.values_mut() {
                if let Some(name) = names.get(&*kind.classname).filter(|name| !name.is_empty()) {
                    kind.name = (*name).into();
                }
            }
        }
    }

    pub fn floor(&self, id: i32) -> Option<&FurniType> {
        self.floor.get(&id)
    }

    pub fn wall(&self, id: i32) -> Option<&FurniType> {
        self.wall.get(&id)
    }

    pub fn types(&self) -> impl Iterator<Item = (&FurniType, bool)> {
        self.floor.values().map(|f| (f, false)).chain(self.wall.values().map(|f| (f, true)))
    }

    pub fn clear_descriptions(&mut self) {
        for kind in self.floor.values_mut().chain(self.wall.values_mut()) {
            kind.description = Box::from("");
        }
    }

    pub fn find_floor(&self, class: &str) -> Option<&FurniType> {
        self.floor.values().find(|f| &*f.classname == class)
    }

    pub fn find_wall(&self, class: &str) -> Option<&FurniType> {
        self.wall.values().find(|f| &*f.classname == class)
    }

    pub fn revision(&self, class: &str) -> u32 {
        let base = base_class(class);
        let library = if base.starts_with(POSTER) { POSTER } else { base };
        self.revisions.get(library).copied().unwrap_or(0)
    }

    pub fn len(&self) -> usize {
        self.floor.len() + self.wall.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub fn base_class(class: &str) -> &str {
    class.split_once('*').map_or(class, |(b, _)| b)
}

pub fn color_index(class: &str) -> u16 {
    class.split_once('*').and_then(|(_, n)| n.parse().ok()).unwrap_or(0)
}

pub struct Gamedata {
    pub variables: Variables,
    pub texts: Variables,
    pub furnidata: Furnidata,
    pub resources: AHashMap<String, String>,
    pub pets: PetTypes,
}

impl Gamedata {
    pub async fn load(http: &Http, site: &str) -> Result<Self, FetchError> {
        let base = format!("{}/gamedata/hashes2", site.trim_end_matches('/'));
        let invalid = |what: &str| FetchError::lasting(base.clone(), format!("invalid {what}"));
        let resources = resources(&http.get_text(&base).await?).map_err(|_| invalid("hashes2"))?;
        let need = |name: &str| resources.get(name).cloned().ok_or_else(|| invalid(name));
        let variables = Variables::parse(&http.get_text(&need("external_variables")?).await?);
        let (texts_url, furnidata_url) = (need("external_texts")?, need(FURNIDATA)?);
        let (texts, furnidata) = platform::task::both(
            async || http.get_text(&texts_url).await.map(|text| Variables::localization(&text)),
            async || Furnidata::parse(&http.get(&furnidata_url).await?).map_err(|_| invalid("furnidata")),
        )
        .await;
        let (texts, furnidata) = (texts?, furnidata?);
        let pets = PetTypes::from_variables(&variables);
        Ok(Self { variables, texts, furnidata, resources, pets })
    }

    pub fn published_furnidata(&self, hash: &str) -> Option<String> {
        let current = self.resources.get(FURNIDATA)?;
        let (folder, old) = current.rsplit_once('/')?;
        (!hash.is_empty() && hash != old).then(|| format!("{folder}/{hash}"))
    }

    pub async fn with_furnidata(&self, http: &Http, url: String) -> Result<Self, FetchError> {
        let furnidata = Furnidata::parse(&http.get(&url).await?).map_err(|_| FetchError::lasting(url.clone(), "invalid furnidata"))?;
        let mut resources = self.resources.clone();
        resources.insert(FURNIDATA.into(), url);
        Ok(Self { variables: self.variables.clone(), texts: self.texts.clone(), furnidata, resources, pets: self.pets.clone() })
    }

    pub async fn worded_like(&self, native: &Furnidata, http: &Http, site: &str) -> Result<Self, FetchError> {
        let base = format!("{}/gamedata/hashes2", site.trim_end_matches('/'));
        let invalid = |what: &str| FetchError::lasting(base.clone(), format!("invalid {what}"));
        let theirs = resources(&http.get_text(&base).await?).map_err(|_| invalid("hashes2"))?;
        let texts_url = theirs.get("external_texts").ok_or_else(|| invalid("external_texts"))?;
        let names = async || match theirs.get(FURNIDATA) {
            Some(url) => http.get(url).await.and_then(|json| Furnidata::parse(&json).map_err(|_| invalid(FURNIDATA))),
            None => Err(invalid(FURNIDATA)),
        };
        let (translation, names) = platform::task::both(async || http.get_text(texts_url).await, names).await;
        let mut texts = self.texts.clone();
        texts.merge_localization(&translation?);
        let mut furnidata = native.clone();
        match names {
            Ok(names) => furnidata.rename_like(&names),
            Err(e) => log::warn!("the names of the furni stay as they are: {e}"),
        }
        Ok(Self { variables: self.variables.clone(), texts, furnidata, resources: self.resources.clone(), pets: self.pets.clone() })
    }

    pub fn furni_url(&self, class: &str, aliases: &ObjectAliases) -> Option<String> {
        let base = base_class(class);
        let template = self.variables.get("flash.dynamic.download.name.template")?;
        let name =
            template.replacen("%typeid%", aliases.alias(base), 1).replacen("%revision%", &self.furnidata.revision(base).to_string(), 1);
        Some(hab(format!("{}{name}", self.variables.get("flash.dynamic.download.url")?)))
    }

    pub fn furni_icon_url(&self, class: &str, aliases: &ObjectAliases) -> Option<String> {
        let template = self.variables.get("flash.dynamic.icon.download.name.template")?;
        let param = class.split_once('*').map_or_else(String::new, |(_, color)| format!("_{color}"));
        let base = base_class(class);
        let name = template
            .replacen("%typeid%", aliases.alias(base), 1)
            .replacen("%revision%", &self.furnidata.revision(base).to_string(), 1)
            .replacen("%param%", &param, 1);
        Some(crate::fetch::absolute(&format!("{}{name}", self.variables.get("flash.dynamic.download.url")?)))
    }

    pub fn pet_url(&self, name: &str) -> Option<String> {
        pets::pet_url(&self.variables, name).map(hab)
    }

    pub fn figure_url(&self, library: &str, revision: &str) -> Option<String> {
        let template = self.variables.get("flash.dynamic.avatar.download.name.template")?;
        let name = template.replace("%libname%", library).replace("%revision%", revision);
        Some(hab(format!("{}{name}", self.variables.get("flash.dynamic.avatar.download.url")?)))
    }

    pub fn avatar_actions_url(&self) -> Option<String> {
        self.variables.get("flash.dynamic.avatar.download.url").map(|u| crate::fetch::absolute(&format!("{u}HabboAvatarActions.xml")))
    }

    pub fn effect_map_url(&self) -> Option<String> {
        self.variables.get("flash.dynamic.avatar.download.url").map(|u| crate::fetch::absolute(&format!("{u}effectmap.xml")))
    }

    pub fn figure_map_url(&self) -> Option<String> {
        self.variables.get("flash.dynamic.avatar.download.configuration").map(|u| crate::fetch::absolute(&u))
    }

    pub fn figure_data_url(&self) -> Option<&str> {
        self.resources.get("figurepartlist").map(String::as_str)
    }
}

fn hab(url: String) -> String {
    let url = crate::fetch::absolute(&url);
    match url.strip_suffix(".swf") {
        Some(base) => format!("{base}.hab"),
        None => url,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn furni_take_the_names_of_another_hotel_and_keep_the_ones_it_lacks() {
        let named = |chair: &str, class: &str| {
            let json = format!(
                r#"{{"roomitemtypes":{{"furnitype":[{{"id":1,"classname":"chair","name":"{chair}"}},{{"id":2,"classname":"{class}","name":"Lamp"}}]}}}}"#
            );
            Furnidata::parse(json.as_bytes()).unwrap()
        };
        let mut own = named("Silla", "lamp");
        own.rename_like(&named("Chair", "other"));
        let name = |id| own.floor(id).map(|kind| &*kind.name);
        assert_eq!((name(1), name(2)), (Some("Chair"), Some("Lamp")));
    }

    #[test]
    fn localizations_trim_skip_empty_values_and_unescape_line_breaks() {
        let texts = Variables::localization("a =  one\\ntwo \nb=\n#c=x");
        assert_eq!(texts.raw("a").as_deref(), Some("one\ntwo"));
        assert_eq!(texts.raw("b").as_deref(), None);
        assert_eq!(texts.raw("#c").as_deref(), None);
    }

    #[test]
    fn embedded_defaults_never_override_external_texts() {
        let mut texts = Variables::parse("a=external");
        texts.fill_missing("a=default\nb=default");
        assert_eq!(texts.get("a").as_deref(), Some("external"));
        assert_eq!(texts.get("b").as_deref(), Some("default"));
    }

    #[test]
    fn a_merged_localization_overrides_and_keeps_the_rest() {
        let mut texts = Variables::localization("a=en\nb=en");
        texts.merge_localization("a=es\nc=es");
        assert_eq!((texts.raw("a").as_deref(), texts.raw("b").as_deref(), texts.raw("c").as_deref()), (Some("es"), Some("en"), Some("es")));
    }

    #[test]
    fn boolean_variables_and_furni_descriptions_follow_the_reference() {
        let v = Variables::parse("a=1\nb=TRUE\nc=true\nd=false\ne=");
        assert_eq!((v.boolean("a"), v.boolean("b"), v.boolean("c"), v.boolean("d"), v.boolean("e")), (true, true, true, false, false));
        let mut fd = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":1,"classname":"box","name":"Box","description":"A box"}]},"wallitemtypes":{"furnitype":[]}}"#,
        )
        .unwrap();
        fd.clear_descriptions();
        let kind = fd.floor(1).unwrap();
        assert_eq!((&*kind.name, &*kind.description), ("Box", ""));
    }

    #[test]
    fn interpolates_variables() {
        assert_eq!(Variables::localization("t=one\\ntwo").raw("t").as_deref(), Some("one\ntwo"));
        let v = Variables::parse("a=x\nb=${a}/y\nc=${b}${missing}\n#d=no\nflash.client.url=https://h/g/\nlib=${flash.client.url}");
        assert_eq!(v.get("b").unwrap(), "x/y");
        assert_eq!(v.get("c").unwrap(), "x/y${missing}");
        assert_eq!(v.get("d"), None);
        assert_eq!(v.get("lib").unwrap(), "https://h/g/");
    }

    #[test]
    fn a_new_hash_replaces_the_one_of_the_loaded_furnidata() {
        let resources = AHashMap::from([(FURNIDATA.to_string(), "https://h/gamedata/furnidata_json/abc".to_string())]);
        let gamedata = Gamedata {
            variables: Variables::default(),
            texts: Variables::default(),
            furnidata: Furnidata::default(),
            resources,
            pets: PetTypes::default(),
        };
        assert_eq!(gamedata.published_furnidata("def").as_deref(), Some("https://h/gamedata/furnidata_json/def"));
        assert_eq!((gamedata.published_furnidata("abc"), gamedata.published_furnidata("")), (None, None));
    }

    #[test]
    fn part_colors_are_parsed() {
        let fd = Furnidata::parse(
            br##"{"roomitemtypes":{"furnitype":[{"id":7,"classname":"box*1","partcolors":{"color":["#993333","#FFFFFF"]}},
                                               {"id":8,"classname":"box*2","partcolors":{"color":"#0098dd"}}]}}"##,
        )
        .unwrap();
        assert_eq!(&*fd.floor(7).unwrap().colors, &[0x993333, 0xFFFFFF]);
        assert_eq!(&*fd.floor(8).unwrap().colors, &[0x0098DD]);
    }

    #[test]
    fn furnidata_and_urls() {
        let fd = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":30,"classname":"chair_norja","revision":61856,"xdim":1,"ydim":1,"offerid":1234,"canrelink":true},
                                               {"id":31,"classname":"chair_norja*2","revision":61000}]},
                 "wallitemtypes":{"furnitype":{"id":4001,"classname":"poster","revision":5}}}"#,
        )
        .unwrap();
        assert_eq!(fd.len(), 3);
        assert_eq!(&*fd.floor(31).unwrap().classname, "chair_norja*2");
        assert_eq!((fd.floor(30).unwrap().offer_id, fd.floor(31).unwrap().offer_id), (1234, NO_OFFER));
        assert_eq!(fd.revision("chair_norja*2"), 61856);
        assert!(fd.floor(30).unwrap().can_relink && !fd.floor(31).unwrap().can_relink);
        assert!(fd.floor(30).unwrap().colors.is_empty());
        assert_eq!(color_index("chair_norja*2"), 2);
        let g = Gamedata {
            variables: Variables::parse(
                "flash.dynamic.download.url=//images.habbo.com/dcr/hof_furni/\nflash.dynamic.download.name.template=%revision%/%typeid%.swf\nflash.dynamic.icon.download.name.template=%revision%/%typeid%%param%_icon.png\nflash.client.url=https://images.habbo.com/gordon/X/\nflash.dynamic.avatar.download.url=${flash.client.url}\nflash.dynamic.avatar.download.name.template=%libname%.swf",
            ),
            texts: Variables::default(),
            furnidata: fd,
            resources: AHashMap::new(),
            pets: PetTypes::default(),
        };
        let mut aliases = ObjectAliases::default();
        assert_eq!(g.furni_url("chair_norja*2", &aliases).unwrap(), "https://images.habbo.com/dcr/hof_furni/61856/chair_norja.hab");
        aliases.set("chair_norja", "chair_norja_v2");
        assert_eq!(g.furni_url("chair_norja*2", &aliases).unwrap(), "https://images.habbo.com/dcr/hof_furni/61856/chair_norja_v2.hab");
        let icon = |class: &str| g.furni_icon_url(class, &aliases).unwrap();
        assert_eq!(icon("chair_norja*2"), "https://images.habbo.com/dcr/hof_furni/61856/chair_norja_v2_2_icon.png");
        assert_eq!(icon("chair_norja"), "https://images.habbo.com/dcr/hof_furni/61856/chair_norja_v2_icon.png");
        assert_eq!(icon("poster12"), "https://images.habbo.com/dcr/hof_furni/5/poster12_icon.png");
        assert_eq!(g.furni_url("poster12", &aliases).unwrap(), "https://images.habbo.com/dcr/hof_furni/5/poster12.hab");
        assert_eq!(g.figure_url("hh_human_body", "1").unwrap(), "https://images.habbo.com/gordon/X/hh_human_body.hab");
    }
}
