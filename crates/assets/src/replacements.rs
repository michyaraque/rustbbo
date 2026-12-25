use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

const POISONED: &str = "nothing fails while the values are held";

pub type Values = BTreeMap<String, String>;

#[derive(Debug, Clone, Default)]
pub struct Replacements(Arc<RwLock<Values>>);

impl Replacements {
    pub fn find(&self, key: &str) -> Option<String> {
        self.0.read().expect(POISONED).get(key).cloned()
    }

    pub fn put(&self, values: Values) -> bool {
        let mut replaced = self.0.write().expect(POISONED);
        let is_changed = *replaced != values;
        *replaced = values;
        is_changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::Variables;

    #[test]
    fn a_replaced_value_is_seen_by_every_copy_until_it_is_given_back() {
        let variables = Variables::parse("base=a/\npicture=${base}x.png\nis_on=false\n");
        let copy = variables.clone();
        let values: Values = [("base", "b/"), ("is_on", "true"), ("new", "1")].map(|(k, v)| (k.to_owned(), v.to_owned())).into();
        assert!(variables.replace(values.clone()) && !variables.replace(values));
        assert_eq!((copy.get("picture").as_deref(), copy.get("new").as_deref()), (Some("b/x.png"), Some("1")));
        assert!(copy.boolean("is_on"));
        assert!(variables.replace(Values::new()));
        assert_eq!((copy.get("picture").as_deref(), copy.get("new")), (Some("a/x.png"), None));
    }
}
