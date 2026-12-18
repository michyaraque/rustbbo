use ui::layout::Layout;
use ui::paint::{Command, Painter, Skins, Theme};
use ui::skin::{Descriptions, Skin};
use ui::text::TextStyles;

struct Folder(std::cell::RefCell<Vec<String>>, ahash::AHashMap<String, Skin>);

impl Skins for Folder {
    fn skin(&self, asset: &str) -> Option<&Skin> {
        self.1.get(asset)
    }
    fn request(&self, asset: &str) {
        self.0.borrow_mut().push(asset.to_string());
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let ui = std::path::PathBuf::from(args.next().expect("window-manager-com folder"));
    let layout_path = args.next().expect("layout xml");
    let d = Descriptions::parse(&std::fs::read_to_string(ui.join("habbo_element_description.xml")).unwrap()).unwrap();
    println!("descriptions: {}", d.len());
    let mut skins = ahash::AHashMap::new();
    for (kind, style) in [("border", 8), ("closebutton", 4), ("container_button", 3), ("bubble", 0)] {
        if let Some(asset) = d.skin_asset(kind, style) {
            let file = ui.join(asset.trim_end_matches("_xml").to_string() + ".xml");
            if let Ok(text) = std::fs::read_to_string(&file) {
                let skin = Skin::parse(&text).unwrap();
                println!("{kind}/{style} -> {asset}: sheet {} size {:?}", skin.asset, skin.size());
                skins.insert(asset.to_string(), skin);
            }
        }
    }
    let folder = Folder(Default::default(), skins);
    let layout = Layout::parse(&std::fs::read_to_string(layout_path).unwrap(), |k| Some(format!("<{k}>"))).unwrap();
    let text = TextStyles::parse(&std::fs::read_to_string(ui.join("text_styles_css.txt")).unwrap_or_default());
    let theme = Theme { descriptions: d, text };
    let mut painter = Painter::new(&theme, &folder);
    let mut out = Vec::new();
    painter.paint(&layout.root, (0, 0), &mut out);
    for c in &out {
        match c {
            Command::Image { asset, dest, .. } => println!("image {asset} {dest:?}"),
            Command::Text { text, rect, spec } => println!("text {text:?} {rect:?} {} {}", spec.face, spec.size),
            Command::Html { html, rect, spec } => println!("html {html:?} {rect:?} {} {}", spec.face, spec.size),
            Command::Bitmap { name, dest, .. } => println!("bitmap {name} {dest:?}"),
            Command::Fill { rect, color, .. } => println!("fill {rect:?} {color:06x}"),
            Command::Skeleton { rect, line } => println!("skeleton {rect:?} {line}"),
            Command::Clip(clip) => println!("clip {clip:?}"),
        }
    }
    println!("missing skins: {:?}", folder.0.borrow());
}
