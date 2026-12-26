use std::hash::Hash;
use std::time::Duration;

use ahash::AHashMap;
pub use platform::cache::ResponseCache;

pub trait Weigh {
    fn weight(&self) -> usize;
}

impl Weigh for Vec<u8> {
    fn weight(&self) -> usize {
        self.capacity()
    }
}

impl<T: Weigh + ?Sized> Weigh for std::sync::Arc<T> {
    fn weight(&self) -> usize {
        (**self).weight()
    }
}

struct Node<K, V> {
    key: K,
    value: V,
    weight: usize,
    prev: u32,
    next: u32,
}

const NIL: u32 = u32::MAX;

pub struct ByteLru<K, V> {
    map: AHashMap<K, u32>,
    slab: Vec<Option<Node<K, V>>>,
    free: Vec<u32>,
    head: u32,
    tail: u32,
    used: usize,
    budget: usize,
}

impl<K: Hash + Eq + Clone, V: Weigh> ByteLru<K, V> {
    pub fn new(budget: usize) -> Self {
        Self { map: AHashMap::new(), slab: Vec::new(), free: Vec::new(), head: NIL, tail: NIL, used: 0, budget }
    }

    pub fn used(&self) -> usize {
        self.used
    }
    pub fn budget(&self) -> usize {
        self.budget
    }
    pub fn len(&self) -> usize {
        self.map.len()
    }
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    fn unlink(&mut self, i: u32) {
        let (prev, next) = {
            let n = self.slab[i as usize].as_ref().unwrap();
            (n.prev, n.next)
        };
        if prev != NIL {
            self.slab[prev as usize].as_mut().unwrap().next = next;
        } else {
            self.head = next;
        }
        if next != NIL {
            self.slab[next as usize].as_mut().unwrap().prev = prev;
        } else {
            self.tail = prev;
        }
    }

    fn push_front(&mut self, i: u32) {
        {
            let n = self.slab[i as usize].as_mut().unwrap();
            n.prev = NIL;
            n.next = self.head;
        }
        if self.head != NIL {
            self.slab[self.head as usize].as_mut().unwrap().prev = i;
        }
        self.head = i;
        if self.tail == NIL {
            self.tail = i;
        }
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        let i = *self.map.get(key)?;
        if self.head != i {
            self.unlink(i);
            self.push_front(i);
        }
        self.slab[i as usize].as_ref().map(|n| &n.value)
    }

    pub fn contains(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    pub fn insert(&mut self, key: K, value: V) -> Vec<(K, V)> {
        let mut evicted = Vec::new();
        if let Some(old) = self.remove(&key) {
            evicted.push((key.clone(), old));
        }
        let weight = value.weight();
        let node = Node { key: key.clone(), value, weight, prev: NIL, next: NIL };
        let i = match self.free.pop() {
            Some(i) => {
                self.slab[i as usize] = Some(node);
                i
            }
            None => {
                self.slab.push(Some(node));
                (self.slab.len() - 1) as u32
            }
        };
        self.map.insert(key, i);
        self.push_front(i);
        self.used += weight;
        while self.used > self.budget && self.tail != NIL && self.tail != i {
            let t = self.tail;
            let k = self.slab[t as usize].as_ref().unwrap().key.clone();
            if let Some(v) = self.remove(&k) {
                evicted.push((k, v));
            }
        }
        evicted
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let i = self.map.remove(key)?;
        self.unlink(i);
        let node = self.slab[i as usize].take().unwrap();
        self.free.push(i);
        self.used -= node.weight;
        Some(node.value)
    }

    pub fn set_budget(&mut self, budget: usize) -> Vec<(K, V)> {
        self.budget = budget;
        let mut evicted = Vec::new();
        while self.used > self.budget && self.tail != NIL {
            let k = self.slab[self.tail as usize].as_ref().unwrap().key.clone();
            if let Some(v) = self.remove(&k) {
                evicted.push((k, v));
            }
        }
        evicted
    }
}

pub fn keep_for(url: &str) -> Option<Duration> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    if rest.contains('?') {
        return None;
    }
    let path = rest.find('/').map(|i| &rest[i..]).unwrap_or("/");
    let forever = Some(Duration::MAX);
    if let Some(after) = path.split("/gordon/").nth(1)
        && after.split('/').next().is_some_and(|seg| seg.bytes().any(|b| b.is_ascii_digit()))
        && after.contains('/')
    {
        return forever;
    }
    if let Some(after) = path.split("/habbo-clients/").nth(1)
        && (after.contains("/generated/") || after.contains("/local_include/"))
    {
        return forever;
    }
    if let Some(after) = path.split("/dcr/hof_furni/").nth(1) {
        let mut parts = after.splitn(2, '/');
        if parts.next().is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())) && parts.next().is_some() {
            return forever;
        }
    }
    if let Some(after) = path.split("/gamedata/").nth(1) {
        let parts: Vec<&str> = after.split('/').collect();
        if parts.len() == 2
            && !parts[0].is_empty()
            && parts[0].bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
            && parts[1].len() >= 32
            && parts[1].bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return forever;
        }
    }
    if rest.starts_with("raw.githubusercontent.com/") {
        return Some(Duration::from_secs(24 * 3600));
    }
    if path.contains("/c_images/") {
        return Some(Duration::from_secs(14 * 24 * 3600));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lru_evicts_by_bytes() {
        let mut c: ByteLru<u32, Vec<u8>> = ByteLru::new(100);
        assert!(c.insert(1, vec![0; 40]).is_empty());
        assert!(c.insert(2, vec![0; 40]).is_empty());
        c.get(&1);
        let out = c.insert(3, vec![0; 40]);
        assert_eq!(out.iter().map(|(k, _)| *k).collect::<Vec<_>>(), vec![2]);
        assert!(c.contains(&1) && c.contains(&3));
        assert_eq!(c.used(), 80);
        let out = c.set_budget(50);
        assert_eq!(out.len(), 1);
        assert_eq!(c.len(), 1);
        let out = c.insert(9, vec![0; 500]);
        assert_eq!(out.len(), 1);
        assert_eq!(c.len(), 1);
    }

    #[test]
    fn keep_rules_match_cache_js() {
        assert_eq!(keep_for("https://images.habbo.com/gordon/flash-assets-PRODUCTION-202412-1/hh_human_body.nitro"), Some(Duration::MAX));
        assert_eq!(keep_for("https://images.habbo.com/habbo-clients/classic-js/prod/147_classic-js-0922c19fdb53/generated/room-com.hab"), Some(Duration::MAX));
        assert_eq!(keep_for("https://images.habbo.com/habbo-clients/classic-js/prod/147_classic-js-0922c19fdb53/local_include/avatar.hab"), Some(Duration::MAX));
        assert_eq!(keep_for("https://images.habbo.com/dcr/hof_furni/61091/chair.nitro"), Some(Duration::MAX));
        assert_eq!(keep_for("https://www.habbo.com/gamedata/furnidata_json/0123456789abcdef0123456789abcdef"), Some(Duration::MAX));
        assert!(keep_for("https://images.habbo.com/c_images/catalogue/icon_1.png").is_some_and(|d| d != Duration::MAX));
        assert_eq!(keep_for("https://images.habbo.com/dcr/hof_furni/61091/chair.nitro?x=1"), None);
        assert_eq!(keep_for("https://www.habbo.com/gamedata/external_texts/1"), None);
    }
}
