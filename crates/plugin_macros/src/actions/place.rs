use proc_macro2::TokenStream;
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{Attribute, Expr};

use super::options::{Options, text};
use crate::image;
use crate::names::pascal;

const COUNT: &str = "count";
const ACTIVE: &str = "active";

fn wrong(attribute: &Attribute, example: &str) -> syn::Error {
    syn::Error::new_spanned(attribute, format!("write it as `{example}`"))
}

/// One of the places of a method.
pub struct Spot {
    pub place: TokenStream,
    pub condition: Option<Expr>,
    pub count: Option<Expr>,
    pub active: Option<Expr>,
}

impl Spot {
    /// Whether the client has to ask how it is now.
    pub fn is_asked(&self) -> bool {
        self.condition.is_some() || self.count.is_some() || self.active.is_some()
    }
}

/// The enum of the first value of a place, with one of its choices.
fn listed(kind: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        "key" => ("Key", "Key::F6"),
        "menu" => ("Menu", "Menu::User"),
        "tab" => ("Page", "Page::Settings"),
        "panel" => ("Panel", "Panel::User"),
        _ => return None,
    })
}

pub fn place(kind: &str, attribute: &Attribute) -> syn::Result<Spot> {
    let borrowed = quote!(::std::borrow::Cow::Borrowed);
    let allowed: &[&str] = match kind {
        "window" => &["width", "height", "resizable"],
        "toolbar" => &[COUNT, ACTIVE],
        _ => &[],
    };
    let options = Options::of(attribute, allowed)?;
    if let (Some((choices, example)), Some(Expr::Lit(value))) = (listed(kind), options.values.first()) {
        return Err(syn::Error::new_spanned(value, format!("write the {kind} as `{example}`: the editor lists them after `{choices}::`")));
    }
    let place = match (kind, options.values.as_slice()) {
        ("settings", []) => quote!(Settings),
        ("overlay", []) => quote!(Overlay),
        ("window", [title]) => {
            let title = text(title)?;
            let size = |name: &str, usual: TokenStream| options.named(name).map_or(usual, |value| quote!(#value));
            let (width, height, resizable) = (size("width", quote!(300)), size("height", quote!(0)), size("resizable", quote!(false)));
            quote!(Window { title: #borrowed(#title), width: #width, height: #height, is_resizable: #resizable })
        }
        ("key", [key]) => quote_spanned!(key.span()=> Key(::plugins::keys::Shortcut::of_place(::plugins::keys::Shortcut::new(#key)))),
        ("key", [first, key]) => {
            quote_spanned!(key.span()=> Key(::plugins::keys::Shortcut::of_place(::plugins::keys::Shortcut::with(#first, #key))))
        }
        ("every", [period]) => quote!(Every(#period)),
        ("command", [name]) => {
            let name = text(name)?;
            if name.value().is_empty() || name.value().contains([' ', ':']) || name.value() != name.value().to_lowercase() {
                return Err(syn::Error::new(name.span(), "a command is one lower case word without the colon"));
            }
            quote!(Command(#borrowed(#name)))
        }
        ("toolbar", [icon, tip]) => {
            let (icon, tip) = (image::expand(&text(icon)?)?, text(tip)?);
            quote!(Toolbar { icon: #icon, tip: #borrowed(#tip) })
        }
        ("menu" | "tab" | "panel", [at, label]) => {
            let label = text(label)?;
            let place = pascal(&format_ident!("{kind}"));
            quote!(#place { at: #at, label: #borrowed(#label) })
        }
        _ => {
            return Err(wrong(
                attribute,
                match kind {
                    "settings" => "#[settings]",
                    "overlay" => "#[overlay]",
                    "window" => "#[window(\"Title\", width = 320)]",
                    "key" => "#[key(Key::F6)] or #[key(Modifier::Ctrl, Key::B)]",
                    "every" => "#[every(Duration::from_secs(1))]",
                    "command" => "#[command(\"name\")]",
                    "toolbar" => "#[toolbar(\"icon.png\", \"What it does\")]",
                    "menu" => "#[menu(Menu::User, \"What it does\")]",
                    "tab" => "#[tab(Page::Settings, \"Title\")]",
                    _ => "#[panel(Panel::User, \"Title\")]",
                },
            ));
        }
    };
    if options.condition.is_some() && matches!(kind, "settings" | "every" | "window") {
        return Err(syn::Error::new_spanned(&options.condition, "this place has no condition: use an `if` inside the method"));
    }
    let (count, active) = (options.named(COUNT).cloned(), options.named(ACTIVE).cloned());
    Ok(Spot { place: quote!(::plugins::actions::Place::#place), condition: options.condition, count, active })
}
