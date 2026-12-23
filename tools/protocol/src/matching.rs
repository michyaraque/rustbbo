use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use serde::Deserialize;

use crate::error::Error;
use crate::protocol::{Extract, MessageEntry, ProtocolFile, short_name};
use crate::syntax::similarity;
use crate::usage::{Evidence, Site, contradicts, pair_by_usage};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverridesSection {
    #[serde(default)]
    pub incoming: BTreeMap<String, Option<u16>>,
    #[serde(default)]
    pub outgoing: BTreeMap<String, Option<u16>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(transparent)]
pub struct Overrides(pub BTreeMap<String, OverridesSection>);

impl Overrides {
    pub fn section(&self, release: &str) -> Option<&OverridesSection> {
        self.0.get(release)
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct NewMessage {
    pub id: u16,
    pub class_var: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MatchCounts {
    pub exact: usize,
    pub detail: usize,
    pub fuzzy: usize,
    pub usage: usize,
    pub order: usize,
}

#[derive(Debug, Clone, Default)]
pub struct KindReport {
    pub unresolved: Vec<String>,
    pub unresolved_before_overrides: Vec<String>,
    pub new_unmatched: Vec<NewMessage>,
    pub quarantined_old: Vec<String>,
    pub quarantined_new: Vec<NewMessage>,
    pub counts: MatchCounts,
    pub dropped: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct HelloReport {
    pub name: String,
    pub id: u16,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub release: String,
    pub events: KindReport,
    pub composers: KindReport,
    pub hello: HelloReport,
}

#[derive(Debug)]
pub struct MismatchError {
    pub report: Report,
}

impl fmt::Display for MismatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();
        for (label, report) in [("incoming", &self.report.events), ("outgoing", &self.report.composers)] {
            if !report.unresolved.is_empty() {
                parts.push(format!("{label}: {}", report.unresolved.join(", ")));
            }
        }
        write!(formatter, "{}: unresolved protocol messages: {}", self.report.release, parts.join("; "))
    }
}

impl std::error::Error for MismatchError {}

#[derive(Debug)]
pub struct Built {
    pub protocol: ProtocolFile,
    pub report: Report,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchMethod {
    Exact,
    Detail,
    Fuzzy,
    Usage,
    Order,
}

#[derive(Debug, Clone)]
struct Match {
    new_index: usize,
    method: MatchMethod,
}

#[derive(Clone)]
struct NamedEntry<'a> {
    entry: &'a MessageEntry,
    name: Option<String>,
}

struct KindMatch {
    matched: HashMap<usize, Match>,
    unresolved: Vec<String>,
    new_unmatched: Vec<NewMessage>,
    quarantined_old: Vec<String>,
    quarantined_new: Vec<NewMessage>,
    counts: MatchCounts,
}

fn named_entries<'a>(
    entries: &'a [MessageEntry],
    names: &BTreeMap<String, u16>,
    label: &str,
    release: &str,
) -> Result<Vec<NamedEntry<'a>>, Error> {
    let mut by_id = HashMap::new();
    for (name, id) in names {
        if by_id.insert(*id, name.clone()).is_some() {
            return Err(Error::msg(format!("protocol {label} maps two names to id {id}")));
        }
    }
    let ids: HashSet<u16> = entries.iter().map(|entry| entry.id).collect();
    for id in by_id.keys() {
        if !ids.contains(id) {
            return Err(Error::msg(format!("protocol {label} names id {id}, which is not in {release}")));
        }
    }
    Ok(entries.iter().map(|entry| NamedEntry { entry, name: by_id.get(&entry.id).cloned() }).collect())
}

fn pair_group(
    old_indices: &[usize],
    new_indices: &[usize],
    matched: &mut HashMap<usize, Match>,
    used_new: &mut HashSet<usize>,
    method: MatchMethod,
) {
    for (position, old_index) in old_indices.iter().enumerate() {
        matched.insert(*old_index, Match { new_index: new_indices[position], method });
        used_new.insert(new_indices[position]);
    }
}

fn detail_matches(
    old: &[NamedEntry],
    new: &[&MessageEntry],
    old_indices: &[usize],
    new_indices: &[usize],
    matched: &mut HashMap<usize, Match>,
    used_new: &mut HashSet<usize>,
) {
    let mut old_groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for &index in old_indices {
        old_groups.entry(old[index].entry.detail.clone()).or_default().push(index);
    }
    let mut new_groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for &index in new_indices {
        new_groups.entry(new[index].detail.clone()).or_default().push(index);
    }
    for (signature, old_group) in &old_groups {
        let Some(new_group) = new_groups.get(signature) else {
            continue;
        };
        if is_plausible(old, new, old_group, new_group) {
            pair_group(old_group, new_group, matched, used_new, MatchMethod::Detail);
        }
    }
}

fn usage_matches(
    old: &[NamedEntry],
    new: &[&MessageEntry],
    (old_indices, new_indices): (&[usize], &[usize]),
    matched: &mut HashMap<usize, Match>,
    used_new: &mut HashSet<usize>,
) {
    let old_indices: Vec<usize> = old_indices.iter().copied().filter(|index| !matched.contains_key(index)).collect();
    let new_indices: Vec<usize> = new_indices.iter().copied().filter(|index| !used_new.contains(index)).collect();
    let old_sites: Vec<&[Site]> = old_indices.iter().map(|&index| old[index].entry.sites.as_slice()).collect();
    let new_sites: Vec<&[Site]> = new_indices.iter().map(|&index| new[index].sites.as_slice()).collect();
    for (left, right, evidence) in pair_by_usage(&old_sites, &new_sites) {
        let method = match evidence {
            Evidence::Usage => MatchMethod::Usage,
            Evidence::Order => MatchMethod::Order,
        };
        matched.insert(old_indices[left], Match { new_index: new_indices[right], method });
        used_new.insert(new_indices[right]);
    }
}

fn is_plausible(old: &[NamedEntry], new: &[&MessageEntry], old_indices: &[usize], new_indices: &[usize]) -> bool {
    let is_alone = old_indices.len() == 1;
    old_indices.len() == new_indices.len()
        && (is_alone
            || old_indices.iter().zip(new_indices).all(|(&left, &right)| !contradicts(&old[left].entry.sites, &new[right].sites)))
}

struct GapAligner<'a, 'b> {
    old: &'a [NamedEntry<'b>],
    new: &'a [&'b MessageEntry],
    matched: &'a mut HashMap<usize, Match>,
    used_new: &'a mut HashSet<usize>,
    quarantined_old: &'a HashSet<usize>,
    quarantined_new: &'a HashSet<usize>,
    threshold: f64,
}

impl GapAligner<'_, '_> {
    fn align(&mut self, old_block: &[usize], new_block: &[usize]) {
        let m = old_block.len();
        let n = new_block.len();
        if m == 0 || n == 0 {
            return;
        }
        let mut score = vec![vec![0f64; n + 1]; m + 1];
        let mut choice = vec![vec![0u8; n + 1]; m + 1];
        for i in 1..=m {
            for j in 1..=n {
                let mut best = score[i - 1][j];
                let mut selected = 0u8;
                if score[i][j - 1] > best {
                    best = score[i][j - 1];
                    selected = 1;
                }
                let old_index = old_block[i - 1];
                let new_index = new_block[j - 1];
                if !self.quarantined_old.contains(&old_index) && !self.quarantined_new.contains(&new_index) {
                    let value = similarity(&self.old[old_index].entry.tokens, &self.new[new_index].tokens);
                    if value >= self.threshold {
                        let candidate = score[i - 1][j - 1] + value - self.threshold;
                        if candidate > best {
                            best = candidate;
                            selected = 2;
                        }
                    }
                }
                score[i][j] = best;
                choice[i][j] = selected;
            }
        }
        let mut i = m;
        let mut j = n;
        while i > 0 || j > 0 {
            if i > 0 && j > 0 && choice[i][j] == 2 {
                let old_index = old_block[i - 1];
                let new_index = new_block[j - 1];
                self.matched.insert(old_index, Match { new_index, method: MatchMethod::Fuzzy });
                self.used_new.insert(new_index);
                i -= 1;
                j -= 1;
            } else if i > 0 && (j == 0 || choice[i][j] == 0) {
                i -= 1;
            } else {
                j -= 1;
            }
        }
    }
}

fn match_kind(old: &[NamedEntry], new: &[&MessageEntry], threshold: f64) -> Result<KindMatch, Error> {
    let mut old_groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, entry) in old.iter().enumerate() {
        old_groups.entry(entry.entry.primary.clone()).or_default().push(index);
    }
    let mut new_groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, entry) in new.iter().enumerate() {
        new_groups.entry(entry.primary.clone()).or_default().push(index);
    }
    let mut matched = HashMap::new();
    let mut used_new = HashSet::new();
    let mut quarantined_old = HashSet::new();
    let mut quarantined_new = HashSet::new();
    for (signature, old_indices) in &old_groups {
        let Some(new_indices) = new_groups.get(signature) else {
            continue;
        };
        if is_plausible(old, new, old_indices, new_indices) {
            pair_group(old_indices, new_indices, &mut matched, &mut used_new, MatchMethod::Exact);
        } else {
            quarantined_old.extend(old_indices.iter().copied());
            quarantined_new.extend(new_indices.iter().copied());
            detail_matches(old, new, old_indices, new_indices, &mut matched, &mut used_new);
            usage_matches(old, new, (old_indices, new_indices), &mut matched, &mut used_new);
        }
    }
    let detail_pairs: Vec<(usize, usize)> = matched
        .iter()
        .filter(|(_, matched)| matched.method != MatchMethod::Exact)
        .map(|(old_index, matched)| (*old_index, matched.new_index))
        .collect();
    for (old_index, new_index) in detail_pairs {
        quarantined_old.remove(&old_index);
        quarantined_new.remove(&new_index);
    }
    let mut anchors: Vec<(usize, usize)> = matched.iter().map(|(old_index, matched)| (*old_index, matched.new_index)).collect();
    anchors.sort_by_key(|(old_index, _)| *old_index);
    for pair in anchors.windows(2) {
        if pair[1].1 <= pair[0].1 {
            return Err(Error::msg("message table order changed"));
        }
    }
    let mut boundaries = anchors.clone();
    boundaries.push((old.len(), new.len()));
    {
        let mut aligner = GapAligner {
            old,
            new,
            matched: &mut matched,
            used_new: &mut used_new,
            quarantined_old: &quarantined_old,
            quarantined_new: &quarantined_new,
            threshold,
        };
        let mut previous_old = None;
        let mut previous_new = None;
        for &(anchor_old, anchor_new) in &boundaries {
            let old_block: Vec<usize> = (previous_old.map_or(0, |index: usize| index + 1)..anchor_old).collect();
            let new_block: Vec<usize> = (previous_new.map_or(0, |index: usize| index + 1)..anchor_new).collect();
            aligner.align(&old_block, &new_block);
            previous_old = Some(anchor_old);
            previous_new = Some(anchor_new);
        }
    }
    let mut unresolved = Vec::new();
    for (index, entry) in old.iter().enumerate() {
        if let Some(name) = &entry.name
            && !matched.contains_key(&index)
        {
            unresolved.push(name.clone());
        }
    }
    let new_unmatched = new
        .iter()
        .enumerate()
        .filter(|(index, _)| !used_new.contains(index))
        .map(|(_, entry)| NewMessage { id: entry.id, class_var: entry.class_var.clone() })
        .collect();
    let mut quarantined_old_indices: Vec<usize> = quarantined_old.into_iter().collect();
    quarantined_old_indices.sort_unstable();
    let quarantined_old = quarantined_old_indices
        .into_iter()
        .map(|index| old[index].name.clone().unwrap_or_else(|| old[index].entry.class_var.clone()))
        .collect();
    let mut quarantined_new_indices: Vec<usize> = quarantined_new.into_iter().collect();
    quarantined_new_indices.sort_unstable();
    let quarantined_new = quarantined_new_indices
        .into_iter()
        .map(|index| NewMessage { id: new[index].id, class_var: new[index].class_var.clone() })
        .collect();
    let mut counts = MatchCounts::default();
    for matched in matched.values() {
        match matched.method {
            MatchMethod::Exact => counts.exact += 1,
            MatchMethod::Detail => counts.detail += 1,
            MatchMethod::Fuzzy => counts.fuzzy += 1,
            MatchMethod::Usage => counts.usage += 1,
            MatchMethod::Order => counts.order += 1,
        }
    }
    Ok(KindMatch { matched, unresolved, new_unmatched, quarantined_old, quarantined_new, counts })
}

fn valid_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && (bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
        && bytes[1..].iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

fn apply_overrides(
    mapping: &mut BTreeMap<String, u16>,
    target: &[MessageEntry],
    overrides: Option<&BTreeMap<String, Option<u16>>>,
    kind: &str,
) -> Result<HashSet<String>, Error> {
    let Some(raw) = overrides else {
        return Ok(HashSet::new());
    };
    let mut overrides = BTreeMap::new();
    for (name, value) in raw {
        if overrides.insert(short_name(name), *value).is_some() {
            return Err(Error::msg(format!("override {name} names a {kind} message that is already overridden")));
        }
    }
    let ids: HashSet<u16> = target.iter().map(|entry| entry.id).collect();
    let mut dropped = HashSet::new();
    for (name, value) in &overrides {
        if !valid_name(name) {
            return Err(Error::msg(format!("invalid override message name {name}")));
        }
        mapping.remove(name);
        if value.is_none() {
            dropped.insert(name.clone());
        }
    }
    for (name, value) in &overrides {
        let Some(value) = value else {
            continue;
        };
        if !ids.contains(value) {
            return Err(Error::msg(format!("override {name} uses unknown {kind} id {value}")));
        }
        for (other, assigned) in mapping.iter() {
            if assigned == value && other != name {
                return Err(Error::msg(format!("override {name} conflicts with {other} on id {value}")));
            }
        }
        mapping.insert(name.clone(), *value);
    }
    Ok(dropped)
}

pub fn build_protocol(
    base: &Extract,
    base_protocol: &ProtocolFile,
    target: &Extract,
    overrides: Option<&OverridesSection>,
    threshold: f64,
) -> Result<Built, Error> {
    let base_events = named_entries(&base.events, &base_protocol.incoming, "incoming", &base.release)?;
    let base_composers = named_entries(&base.composers, &base_protocol.outgoing, "outgoing", &base.release)?;
    let hello_name = base_composers
        .iter()
        .find(|entry| entry.entry.id == base.hello_composer_id)
        .and_then(|entry| entry.name.clone())
        .ok_or_else(|| Error::msg(format!("base protocol {} does not name the hello composer", base_protocol.release.build)))?;
    let hello_id = target.hello_composer_id;
    let mut event_map = BTreeMap::new();
    let mut composer_map = BTreeMap::new();
    composer_map.insert(hello_name.clone(), hello_id);
    let base_composer_entries: Vec<NamedEntry> =
        base_composers.iter().filter(|entry| entry.entry.id != base.hello_composer_id).cloned().collect();
    let target_events: Vec<&MessageEntry> = target.events.iter().collect();
    let target_composers: Vec<&MessageEntry> = target.composers.iter().filter(|entry| entry.id != hello_id).collect();
    let events_result = match_kind(&base_events, &target_events, threshold)?;
    let composers_result = match_kind(&base_composer_entries, &target_composers, threshold)?;
    for (old_index, matched) in &events_result.matched {
        if let Some(name) = &base_events[*old_index].name {
            event_map.insert(name.clone(), target_events[matched.new_index].id);
        }
    }
    for (old_index, matched) in &composers_result.matched {
        if let Some(name) = &base_composer_entries[*old_index].name {
            composer_map.insert(name.clone(), target_composers[matched.new_index].id);
        }
    }
    let dropped_events = apply_overrides(&mut event_map, &target.events, overrides.map(|section| &section.incoming), "incoming")?;
    let dropped_composers =
        apply_overrides(&mut composer_map, &target.composers, overrides.map(|section| &section.outgoing), "outgoing")?;
    let mut report = Report {
        release: target.release.clone(),
        hello: HelloReport { name: hello_name, id: hello_id },
        events: KindReport {
            unresolved: Vec::new(),
            unresolved_before_overrides: events_result.unresolved,
            new_unmatched: events_result.new_unmatched,
            quarantined_old: events_result.quarantined_old,
            quarantined_new: events_result.quarantined_new,
            counts: events_result.counts,
            dropped: Vec::new(),
        },
        composers: KindReport {
            unresolved: Vec::new(),
            unresolved_before_overrides: composers_result.unresolved,
            new_unmatched: composers_result.new_unmatched,
            quarantined_old: composers_result.quarantined_old,
            quarantined_new: composers_result.quarantined_new,
            counts: composers_result.counts,
            dropped: Vec::new(),
        },
    };
    for entry in &base_events {
        if let Some(name) = &entry.name
            && !event_map.contains_key(name)
            && !dropped_events.contains(name)
        {
            report.events.unresolved.push(name.clone());
        }
    }
    for entry in &base_composers {
        if let Some(name) = &entry.name
            && !composer_map.contains_key(name)
            && !dropped_composers.contains(name)
        {
            report.composers.unresolved.push(name.clone());
        }
    }
    for report in [&mut report.events, &mut report.composers] {
        report.unresolved.sort();
        report.unresolved.dedup();
    }
    let mut dropped_events: Vec<String> = dropped_events.into_iter().collect();
    dropped_events.sort();
    report.events.dropped = dropped_events;
    let mut dropped_composers: Vec<String> = dropped_composers.into_iter().collect();
    dropped_composers.sort();
    report.composers.dropped = dropped_composers;
    let named_event_ids: HashSet<u16> = event_map.values().copied().collect();
    report.events.new_unmatched.retain(|entry| !named_event_ids.contains(&entry.id));
    let named_composer_ids: HashSet<u16> = composer_map.values().copied().collect();
    report.composers.new_unmatched.retain(|entry| !named_composer_ids.contains(&entry.id));
    if !report.events.unresolved.is_empty() || !report.composers.unresolved.is_empty() {
        return Err(Error::Mismatch(Box::new(MismatchError { report })));
    }
    let protocol = ProtocolFile::for_extract(target, event_map, composer_map)?;
    Ok(Built { protocol, report })
}
