use std::borrow::Cow;

use ahash::AHashMap;
use serde::Deserialize;
use serde::de::IgnoredAny;

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Text<'a> {
    #[serde(borrow)]
    Written(Cow<'a, str>),
    Other(IgnoredAny),
}

impl Text<'_> {
    fn written(self) -> Option<Box<str>> {
        match self {
            Self::Written(text) => Some(text.into()),
            Self::Other(_) => None,
        }
    }
}

#[derive(Debug, Deserialize)]
struct Entry<'a> {
    #[serde(default, borrow)]
    code: Option<Text<'a>>,
    #[serde(default, borrow)]
    name: Option<Text<'a>>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OneOrMany<'a> {
    #[serde(borrow)]
    Many(Vec<Entry<'a>>),
    #[serde(borrow)]
    One(Entry<'a>),
}

#[derive(Debug, Deserialize)]
struct List<'a> {
    #[serde(borrow)]
    product: Option<OneOrMany<'a>>,
}

#[derive(Debug, Deserialize)]
struct Document<'a> {
    #[serde(borrow)]
    productdata: Option<List<'a>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Products {
    names: AHashMap<Box<str>, Box<str>>,
}

impl Products {
    pub fn parse(json: &[u8]) -> Result<Self, serde_json::Error> {
        let document: Document = serde_json::from_slice(json)?;
        let entries = match document.productdata.and_then(|list| list.product) {
            Some(OneOrMany::Many(entries)) => entries,
            Some(OneOrMany::One(entry)) => vec![entry],
            None => Vec::new(),
        };
        let names = entries
            .into_iter()
            .filter_map(|entry| {
                let code = entry.code.and_then(Text::written).filter(|code| !code.is_empty())?;
                Some((code, entry.name.and_then(Text::written).unwrap_or_default()))
            })
            .collect();
        Ok(Self { names })
    }

    pub fn name(&self, code: &str) -> Option<&str> {
        self.names.get(code).map(|name| &**name)
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn products_are_named_by_code() {
        let json = br#"{"productdata":{"product":[{"code":"chair","name":"A \"soft\" chair","description":"x"},{"code":"","name":"none"},{"code":"bare"},{"code":25,"name":"Set"}]}}"#;
        let products = Products::parse(json).unwrap();
        assert_eq!(products.len(), 2);
        assert_eq!(products.name("chair"), Some("A \"soft\" chair"));
        assert_eq!(products.name("bare"), Some(""));
        assert_eq!(products.name("table"), None);
    }

    #[test]
    fn a_single_product_and_an_empty_document_are_accepted() {
        let one = Products::parse(br#"{"productdata":{"product":{"code":"lamp","name":"Lamp"}}}"#).unwrap();
        assert_eq!(one.name("lamp"), Some("Lamp"));
        assert!(Products::parse(b"{}").unwrap().is_empty());
        assert!(Products::parse(b"<products/>").is_err());
    }
}
