use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use crate::pages::{FENCE, Page, all, root};

fn plain(page: &Page) -> impl Iterator<Item = (usize, &str)> {
    let mut is_code = false;
    let lines = page.text.lines().enumerate().map(|(at, line)| (at + 1, line));
    lines.filter(move |(_, line)| {
        let is_fence = line.starts_with(FENCE);
        is_code ^= is_fence;
        !is_code && !is_fence
    })
}

/// The name GitHub gives to a title, to go to it with `#name`.
fn anchor(title: &str) -> String {
    let kept = title.trim().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'));
    kept.map(|c| if c == ' ' { '-' } else { c.to_ascii_lowercase() }).collect()
}

fn anchors(page: &Page) -> BTreeSet<String> {
    plain(page).filter(|(_, line)| line.starts_with('#')).map(|(_, line)| anchor(line.trim_start_matches('#'))).collect()
}

fn targets(line: &str) -> impl Iterator<Item = &str> {
    line.split("](").skip(1).filter_map(|rest| rest.split(')').next())
}

fn joined(page: &str, link: &str) -> String {
    let mut path = PathBuf::from(page);
    path.pop();
    for part in Path::new(link).components() {
        if part == Component::ParentDir {
            path.pop();
        } else {
            path.push(part);
        }
    }
    path.to_string_lossy().replace('\\', "/")
}

#[test]
fn every_link_leads_somewhere() {
    let pages = all();
    let mut lost = Vec::new();
    for page in &pages {
        for (at, line) in plain(page) {
            for link in targets(line).filter(|link| !link.starts_with("https://")) {
                let (file, title) = link.split_once('#').unwrap_or((link, ""));
                let path = if file.is_empty() { page.path.clone() } else { joined(&page.path, file) };
                let is_there = match pages.iter().find(|page| page.path == path) {
                    Some(page) => title.is_empty() || anchors(page).contains(title),
                    None => title.is_empty() && root().join(&path).exists(),
                };
                if !is_there {
                    lost.push(format!("{}:{at}: {link}", page.path));
                }
            }
        }
    }
    assert!(lost.is_empty(), "these links lead nowhere:\n{}", lost.join("\n"));
}

#[test]
fn no_page_has_the_same_title_twice() {
    for page in all() {
        let count = plain(&page).filter(|(_, line)| line.starts_with('#')).count();
        assert_eq!(anchors(&page).len(), count, "{}: a link to a repeated title goes to the first one", page.path);
    }
}

#[test]
fn the_front_page_leads_to_every_chapter() {
    let pages = all();
    let front = &pages[0];
    let linked: BTreeSet<String> = plain(front).flat_map(|(_, line)| targets(line)).map(|link| joined(&front.path, link)).collect();
    let is_chapter = |path: &str| path.matches('/').count() == 2;
    let missing: Vec<&str> =
        pages.iter().map(|page| page.path.as_str()).filter(|path| is_chapter(path) && !linked.contains(*path)).collect();
    assert!(missing.is_empty(), "docs/plugins.md does not mention {missing:?}");
}
