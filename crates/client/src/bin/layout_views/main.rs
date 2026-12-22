mod diff;
mod emit;
mod files;
mod theme;

use std::cell::RefCell;
use std::path::PathBuf;

use ahash::AHashMap;
use assets::cache::ResponseCache;
use assets::fetch::Http;
use assets::gamedata::Variables;
use client::content::deferred::DEFERRED;
use client::content::{Bundle, DEFAULT_CLIENT_ASSETS, LayoutSource, Skinning, UiContent};
use client::views::{self, view_name};
use framework::View;
use markup::Theme;
use platform::task::block_on;
use ui::expand::{Templates, expand};
use ui::layout::{Layout, Node};
use ui::skin::{Descriptions, Skin};

const DESCRIPTIONS: &str = "habbo_element_description_xml";

#[derive(Default)]
struct Reference {
    layouts: Vec<(String, String)>,
    elements: String,
    controls: Vec<(String, String)>,
    skins: Vec<(String, String)>,
}

struct XmlLayouts<'a> {
    http: &'a Http,
    texts: &'a Variables,
    seen: RefCell<Reference>,
}

impl LayoutSource for XmlLayouts<'_> {
    fn skinning(&self, bundle: &Bundle) -> Result<Skinning, String> {
        let elements = block_on(bundle.text(self.http, DESCRIPTIONS))?;
        let descriptions = Descriptions::parse(&elements).map_err(|e| e.to_string())?;
        let mut seen = self.seen.borrow_mut();
        seen.elements = elements;
        let mut templates = Templates::default();
        let mut names: Vec<&str> = descriptions.window_layouts().filter(|n| bundle.url(n).is_some()).collect();
        names.sort_unstable();
        names.dedup();
        for name in names {
            let xml = block_on(bundle.text(self.http, name))?;
            templates.insert(name, &xml).map_err(|e| format!("{name}: {e}"))?;
            seen.controls.push((name.to_string(), xml));
        }
        let mut skins = AHashMap::new();
        let mut assets: Vec<&str> = descriptions.entries().map(|(_, _, d)| &*d.asset).filter(|a| !a.is_empty()).collect();
        assets.sort_unstable();
        assets.dedup();
        for name in assets {
            let Ok(xml) = block_on(bundle.text(self.http, name)) else { continue };
            skins.insert(name.into(), Skin::parse(&xml).map_err(|e| format!("{name}: {e}"))?);
            seen.skins.push((name.to_string(), xml));
        }
        Ok(Skinning { descriptions, templates, skins })
    }

    fn layout(&self, bundle: &Bundle, name: &str, descriptions: &Descriptions, templates: &Templates) -> Result<Layout, String> {
        let xml = block_on(bundle.text(self.http, name))?;
        let mut seen = self.seen.borrow_mut();
        match seen.layouts.iter().find(|(n, _)| n == name) {
            Some((_, known)) if *known != xml => return Err(format!("{name} differs between bundles")),
            Some(_) => {}
            None => seen.layouts.push((name.to_string(), xml.clone())),
        }
        let mut layout = Layout::parse(&xml, |key| self.texts.get(key)).map_err(|e| e.to_string())?;
        expand(&mut layout.root, descriptions, templates);
        Ok(layout)
    }
}

type Lookup = dyn Fn(&str) -> Option<String>;

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn view(name: &str, html: String) -> View {
    View { name: leak(name.to_string()), html: leak(html) }
}

fn check_view(view: &View, xml: &str, classes: &str, reference: &Skinning, ours: &Skinning) -> Result<(), String> {
    let shared = views::components();
    let lookups: [&Lookup; 2] = [&|k| Some(format!("<{k}>")), &|_| None];
    for lookup in lookups {
        let mut expected = Layout::parse(xml, lookup).map_err(|e| e.to_string())?.root;
        expand(&mut expected, &reference.descriptions, &reference.templates);
        let document = views::document_with(classes, view, &shared, &ours.descriptions, lookup)?;
        let theme = Theme { descriptions: &ours.descriptions, templates: &ours.templates };
        let actual = document.instantiate(theme, |_, _| (0.0, 0.0)).map_err(|e| e.to_string())?;
        if let Some(difference) = diff::first(&expected, &actual, "") {
            return Err(difference);
        }
    }
    Ok(())
}

fn check_theme(seen: &Reference, reference: &Skinning, ours: &Skinning) -> Vec<String> {
    let mut failures = Vec::new();
    if theme::normalized(&reference.descriptions) != ours.descriptions {
        failures.push("element table differs".to_string());
    }
    for (name, _) in &seen.skins {
        if reference.skins.get(name.as_str()) != ours.skins.get(view_name(name).as_str()) {
            failures.push(format!("skin {name} differs"));
        }
    }
    for (name, _) in &seen.controls {
        let wrap = |t: Option<(ui::skin::Rect, &[Node])>| t.map(|(size, nodes)| Node { rect: size, children: nodes.to_vec(), ..Node::default() });
        match (wrap(reference.templates.get(name)), wrap(ours.templates.get(&view_name(name)))) {
            (Some(a), Some(b)) => {
                if let Some(difference) = diff::first(&a, &b, "") {
                    failures.push(format!("control {name}: {difference}"));
                }
            }
            _ => failures.push(format!("control {name} missing")),
        }
    }
    failures
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, file] = args.as_slice()
        && flag == "--fragment"
    {
        let xml = std::fs::read_to_string(file).expect("fragment file");
        let root = Layout::parse(&xml, |k| Some(format!("${{{k}}}"))).expect("fragment layout").root;
        let converted = emit::view(&root);
        println!("{}", converted.html);
        for (name, declaration) in converted.atoms {
            println!("global .{name} {{ {declaration} }}");
        }
        return;
    }
    let update = args.iter().any(|a| a == "--update");
    let inbox = PathBuf::from(args.iter().find(|a| !a.starts_with("--")).expect("usage: layout_views <inbox folder> [--update]"));
    let http = Http::new(Some(ResponseCache::new("cache")));
    let (texts, variables) = (Variables::default(), Variables::default());
    let source = XmlLayouts { http: &http, texts: &texts, seen: RefCell::new(Reference::default()) };
    let content = block_on(UiContent::load(&http, DEFAULT_CLIENT_ASSETS, &variables, &source)).expect("ui content");
    for deferred in DEFERRED {
        let bundle = block_on(Bundle::load(&http, DEFAULT_CLIENT_ASSETS, deferred.bundle)).expect("deferred bundle");
        for name in deferred.layouts {
            source.layout(&bundle, name, &content.theme.descriptions, &content.templates).expect("deferred layout");
        }
    }
    let seen = source.seen.into_inner();
    let reference = Skinning { descriptions: content.theme.descriptions, templates: content.templates, skins: content.skins };
    let tree = files::Tree::new("crates/client/src");
    if update {
        files::update(&tree, &inbox, &seen);
    }
    let disk = files::Disk::read(&tree);
    let ours = disk.skinning().unwrap_or_else(|e| panic!("converted theme: {e}"));
    let mut failures = check_theme(&seen, &reference, &ours);
    let mut missing = 0;
    for (name, xml) in &seen.layouts {
        let Some(html) = disk.view(&view_name(name)) else {
            missing += 1;
            failures.push(format!("{name}: no view, run with --update"));
            continue;
        };
        if let Err(e) = check_view(&view(&view_name(name), html), xml, &disk.classes, &reference, &ours) {
            failures.push(format!("{name}: {e}"));
        }
    }
    for failure in &failures {
        eprintln!("{failure}");
    }
    println!(
        "{} views, {} skins, {} controls, element table: {} differences, {missing} missing",
        seen.layouts.len(),
        seen.skins.len(),
        seen.controls.len(),
        failures.len()
    );
    if !failures.is_empty() {
        std::process::exit(1);
    }
}
