//! What each place can give to the method under it.

use syn::{Attribute, Expr, FnArg, GenericArgument, Pat, PathArguments, Signature, Type};

/// What each menu and panel gives.
const THINGS: [(&str, &str); 6] =
    [("User", "User"), ("Me", "User"), ("Bot", "Bot"), ("Pet", "Pet"), ("Furni", "Furni"), ("Friend", "Friend")];

/// What needs that somebody writes it.
const WRITTEN: [&str; 11] = ["Bot", "Pet", "FurniClass", "Friend", "Tile", "Color", "i32", "u8", "u32", "u64", "f32"];

/// What takes every word that is left of a command.
const REST: [&str; 5] = ["String", "Bot", "Pet", "Furni", "FurniClass"];

/// The places that give nothing.
const EMPTY: [&str; 3] = ["key", "toolbar", "every"];

struct Wanted<'a> {
    kind: &'a Type,
    pat: &'a Pat,
    name: String,
    is_optional: bool,
}

fn last_name(kind: &Type) -> Option<(String, Option<&Type>)> {
    let Type::Path(path) = kind else { return None };
    let last = path.path.segments.last()?;
    let inside = match &last.arguments {
        PathArguments::AngleBracketed(inside) => {
            inside.args.iter().find_map(|argument| if let GenericArgument::Type(kind) = argument { Some(kind) } else { None })
        }
        _ => None,
    };
    Some((last.ident.to_string(), inside))
}

impl<'a> Wanted<'a> {
    fn of(input: &'a FnArg) -> Option<Self> {
        let FnArg::Typed(typed) = input else { return None };
        let (kind, pat) = (typed.ty.as_ref(), typed.pat.as_ref());
        let (name, is_optional) = match last_name(kind) {
            Some((name, Some(inside))) if name == "Option" => (last_name(inside).map(|(name, _)| name).unwrap_or_default(), true),
            Some((name, _)) => (name, false),
            None => (String::new(), false),
        };
        Some(Self { kind, pat, name, is_optional })
    }

    fn is_one_of(&self, names: &[&str]) -> bool {
        names.contains(&self.name.as_str())
    }

    fn needs_words(&self) -> bool {
        self.is_one_of(&WRITTEN) && !self.is_optional
    }

    fn error(&self, help: String) -> syn::Error {
        syn::Error::new_spanned(self.kind, help)
    }

    fn written(&self) -> String {
        let Self { pat, name, .. } = self;
        format!("{}: Option<{name}>", quote::quote!(#pat))
    }
}

/// The choice of a menu or of a panel, such as `User` in `#[menu(Menu::User, "…")]`.
fn chosen(attribute: &Attribute) -> Option<String> {
    let first = attribute.parse_args_with(|input: syn::parse::ParseStream| {
        let first = input.parse::<Expr>()?;
        input.parse::<proc_macro2::TokenStream>().map(|_| first)
    });
    let Ok(Expr::Path(path)) = first else { return None };
    path.path.segments.last().map(|choice| choice.ident.to_string())
}

/// Refuses what would compile and never run: an argument that no place, or one of them, can give.
pub fn check(method: &Signature, places: &[(&str, Attribute)], is_asked: bool) -> syn::Result<()> {
    let is_drawn = places.iter().any(|(kind, _)| matches!(*kind, "window" | "tab" | "settings" | "panel"));
    let wanted: Vec<Wanted> = method.inputs.iter().filter_map(Wanted::of).skip(usize::from(is_drawn)).collect();
    if is_asked || places.iter().any(|(kind, _)| *kind == "command") {
        let middle = wanted.split_last().map_or(&[][..], |(_, before)| before);
        if let Some(greedy) = middle.iter().find(|wanted| wanted.is_one_of(&REST)) {
            let help = format!("a `{}` takes the rest of the line, so nothing is left for what comes after: put it last", greedy.name);
            return Err(greedy.error(help));
        }
    }
    for (kind, attribute) in places {
        let given = match *kind {
            "menu" | "panel" => chosen(attribute).and_then(|choice| {
                let (_, thing) = THINGS.iter().find(|(name, _)| *name == choice)?;
                Some((choice, *thing))
            }),
            _ => None,
        };
        let Some((choice, thing)) = given else {
            if let Some(alone) = wanted.iter().find(|wanted| wanted.needs_words()).filter(|_| EMPTY.contains(kind) && !is_asked) {
                let help = format!(
                    "`#[{kind}]` gives nothing to the method, so it would never run: write `{}`, or `#[ask(\"…\")]` over it to ask the player",
                    alone.written()
                );
                return Err(alone.error(help));
            }
            continue;
        };
        let Some((first, others)) = wanted.split_first() else { continue };
        let fits = first.name == thing || first.name == "String" || (first.name == "FurniClass" && thing == "Furni");
        if !fits && (first.is_one_of(&WRITTEN) || THINGS.iter().any(|(_, thing)| first.name == *thing)) {
            let place = if *kind == "menu" { "Menu" } else { "Panel" };
            let help = format!("`{place}::{choice}` gives a `{thing}`: receive it as `{}: {thing}`", thing.to_lowercase());
            return Err(first.error(help));
        }
        let others = if is_asked { others.split_last().map_or(others, |(_, before)| before) } else { others };
        if let Some(other) = others.iter().find(|other| other.needs_words()) {
            let help = format!("a menu only gives the `{thing}`, so it would never run: write `{}`", other.written());
            return Err(other.error(help));
        }
    }
    Ok(())
}
