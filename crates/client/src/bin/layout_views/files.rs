use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use client::content::Skinning;
use client::views::{self, view_name};
use framework::View;
use ui::layout::Layout;
use ui::skin::Descriptions;

use crate::{Reference, emit, theme, view};

const SKIN: &str = "views/skin";
const CLASSES: &str = "views/classes.css";

pub struct Tree {
    root: PathBuf,
    views: BTreeMap<String, PathBuf>,
}

impl Tree {
    pub fn new(root: &str) -> Self {
        let root = PathBuf::from(root);
        let skin = root.join(SKIN);
        let mut views = BTreeMap::new();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if path != skin {
                        stack.push(path);
                    }
                } else if path.extension().is_some_and(|e| e == "html")
                    && let Some(stem) = path.file_stem()
                {
                    views.insert(stem.to_string_lossy().into_owned(), dir.clone());
                }
            }
        }
        Self { root, views }
    }

    fn skin(&self, part: &str) -> PathBuf {
        self.root.join(SKIN).join(part)
    }
}

fn write(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).expect("folder");
    }
    std::fs::write(path, text).expect("write");
}

fn clear(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().extension().is_some_and(|e| e == "html" || e == "css") {
            std::fs::remove_file(entry.path()).expect("remove");
        }
    }
}

fn styles(elements: &str) -> Vec<i32> {
    let descriptions = Descriptions::parse(elements).expect("element descriptions");
    let mut styles: Vec<i32> = descriptions.entries().map(|(_, style, _)| style).collect();
    styles.sort_unstable();
    styles.dedup();
    styles
}

fn classes(atoms: &BTreeMap<String, String>, elements: &str) -> String {
    let mut out = String::from(".absolute,\n.absolute * {\n  position: absolute;\n}\n");
    let mut all = atoms.clone();
    for style in styles(elements) {
        all.entry(format!("skin-{style}")).or_insert_with(|| format!("--skin-style: {style}"));
    }
    let mut skins: Vec<(&String, &String)> = all.iter().filter(|(n, _)| n.starts_with("skin-")).collect();
    skins.sort_by_key(|(n, _)| n.trim_start_matches("skin-").parse::<i32>().unwrap_or(i32::MIN));
    let rest = all.iter().filter(|(n, _)| !n.starts_with("skin-"));
    for (name, declaration) in skins.into_iter().chain(rest) {
        let _ = write!(out, "\n.{name} {{\n  {declaration};\n}}\n");
    }
    out
}

fn list(names: &[String]) -> String {
    names.iter().map(|n| format!("    \"{n}\",\n")).collect()
}

pub fn update(tree: &Tree, inbox: &Path, seen: &Reference) {
    let mut atoms = BTreeMap::new();
    let mut locals: Vec<(String, String)> = Vec::new();
    let mut absorb = |name: &str, converted: &emit::View| {
        for (atom, declaration) in &converted.atoms {
            let known = atoms.entry(atom.clone()).or_insert_with(|| declaration.clone());
            assert_eq!(known, declaration, "global class .{atom} has two meanings");
        }
        locals.extend(converted.locals.iter().map(|l| (name.to_string(), l.clone())));
    };
    write(&tree.skin("elements.css"), &theme::elements(&seen.elements));
    clear(&tree.skin("skins"));
    let mut skins: Vec<String> = Vec::new();
    for (name, xml) in &seen.skins {
        let name = view_name(name);
        write(&tree.skin(&format!("skins/{name}.css")), &theme::skin(xml));
        skins.push(name);
    }
    skins.sort();
    let entries: String = skins.iter().map(|n| format!("    (\"{n}\", include_str!(\"{n}.css\")),\n")).collect();
    write(&tree.skin("skins/mod.rs"), &format!("pub const SKINS: &[(&str, &str)] = &[\n{entries}];\n"));
    clear(&tree.skin("controls"));
    let mut controls: Vec<String> = Vec::new();
    for (name, xml) in &seen.controls {
        let name = view_name(name);
        let (converted, _) = theme::control(xml);
        absorb(&name, &converted);
        write(&tree.skin(&format!("controls/{name}.html")), &converted.html);
        controls.push(name);
    }
    controls.sort();
    write(
        &tree.skin("controls/mod.rs"),
        &format!("use framework::View;\n\npub const CONTROLS: &[View] = framework::views![\n{}];\n", list(&controls)),
    );
    for (name, xml) in &seen.layouts {
        let name = view_name(name);
        let root = Layout::parse(xml, |k| Some(format!("${{{k}}}"))).expect("reference layout").root;
        let converted = emit::view(&root);
        absorb(&name, &converted);
        let folder = tree.views.get(&name).cloned().unwrap_or_else(|| inbox.to_path_buf());
        write(&folder.join(format!("{name}.html")), &converted.html);
        let _ = std::fs::remove_file(folder.join(format!("{name}.css")));
    }
    let clashes: Vec<String> = locals.iter().filter(|(_, l)| atoms.contains_key(l)).map(|(v, l)| format!("{v}: .{l}")).collect();
    assert!(clashes.is_empty(), "local classes named like global ones: {clashes:?}");
    write(&tree.root.join(CLASSES), &classes(&atoms, &seen.elements));
}

pub struct Disk {
    pub classes: String,
    elements: String,
    skins: Vec<(String, String)>,
    controls: Vec<View>,
    views: BTreeMap<String, PathBuf>,
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn stems(dir: &Path, extension: &str) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == extension))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    out.sort();
    out
}

impl Disk {
    pub fn read(tree: &Tree) -> Self {
        let fresh = Tree::new(&tree.root.to_string_lossy());
        let skins_dir = tree.skin("skins");
        let controls_dir = tree.skin("controls");
        Self {
            classes: read(&tree.root.join(CLASSES)),
            elements: read(&tree.skin("elements.css")),
            skins: stems(&skins_dir, "css").into_iter().map(|n| (read(&skins_dir.join(format!("{n}.css"))), n)).map(|(css, n)| (n, css)).collect(),
            controls: stems(&controls_dir, "html")
                .into_iter()
                .map(|n| view(&n, read(&controls_dir.join(format!("{n}.html")))))
                .collect(),
            views: fresh.views,
        }
    }

    pub fn skinning(&self) -> Result<Skinning, String> {
        let skins: Vec<(&str, &str)> = self.skins.iter().map(|(n, c)| (n.as_str(), c.as_str())).collect();
        views::skinning(&self.classes, &self.elements, &self.controls, &skins)
    }

    pub fn view(&self, name: &str) -> Option<String> {
        let folder = self.views.get(name)?;
        Some(read(&folder.join(format!("{name}.html"))))
    }
}
