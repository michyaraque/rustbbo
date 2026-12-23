use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};
use syn::{Fields, ItemStruct, LitStr};

use crate::files;

const FOLDER: &str = "views";

#[derive(Debug, PartialEq, Eq)]
struct Found {
    id: String,
    part: &'static str,
}

fn attribute<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let is_whole = rest[..at].ends_with(|before: char| before.is_whitespace());
        rest = &rest[at + name.len()..];
        let Some(value) = rest.trim_start().strip_prefix('=').map(str::trim_start).filter(|_| is_whole) else { continue };
        let quote = value.chars().next().filter(|quote| matches!(quote, '"' | '\''))?;
        return value[1..].split(quote).next();
    }
    None
}

fn part(element: &str, kind: Option<&str>) -> &'static str {
    match (element, kind) {
        ("p" | "span" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "strong" | "label", _) => "TextPart",
        ("button" | "a" | "ui-button-thick", _) => "ButtonPart",
        ("input", Some("checkbox" | "radio")) => "TogglePart",
        ("input", _) => "FieldPart",
        ("select", _) => "MenuPart",
        ("img", _) => "ImagePart",
        _ => "SectionPart",
    }
}

fn elements(html: &str) -> Vec<Found> {
    let mut found = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let end = if rest.starts_with("!--") { "-->" } else { ">" };
        let Some((tag, after)) = rest.split_once(end) else { break };
        rest = after;
        let element = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or_default();
        if element == "style" {
            rest = rest.split_once("</style>").map_or("", |(_, after)| after);
        } else if let Some(id) = attribute(tag, "id").filter(|_| end == ">") {
            found.push(Found { id: id.to_owned(), part: part(element, attribute(tag, "type")) });
        }
    }
    found
}

pub fn expand(name: &LitStr, item: ItemStruct) -> syn::Result<TokenStream> {
    let path = files::find(name, FOLDER)?;
    if !matches!(item.fields, Fields::Unit) {
        return Err(syn::Error::new_spanned(&item.fields, "leave it empty: its fields are the `id`s of the view"));
    }
    let html = std::fs::read_to_string(&path).map_err(|e| syn::Error::new(name.span(), format!("the view cannot be read: {e}")))?;
    let found = elements(&html);
    let mut names: Vec<Ident> = Vec::new();
    for element in &found {
        let id = &element.id;
        let ident = syn::parse_str::<Ident>(id)
            .map_err(|_| syn::Error::new(name.span(), format!("the id \"{id}\" must be like the name of a variable")))?;
        if names.contains(&ident) {
            return Err(syn::Error::new(name.span(), format!("the id \"{id}\" is twice in the view")));
        }
        names.push(ident);
    }
    let parts: Vec<Ident> = found.iter().map(|element| format_ident!("{}", element.part)).collect();
    let ids: Vec<&String> = found.iter().map(|element| &element.id).collect();
    let helps: Vec<String> = found.iter().map(|element| format!("The element `{}` of `{}`.", element.id, name.value())).collect();
    let (attributes, visibility, view) = (&item.attrs, &item.vis, &item.ident);
    let path = path.to_string_lossy();
    Ok(quote! {
        #(#attributes)*
        #[allow(dead_code)]
        #visibility struct #view {
            #(#[doc = #helps] pub #names: ::plugins::ui::#parts),*
        }

        const _: &str = include_str!(#path);

        impl ::plugins::ui::ViewFile for #view {
            const FILE: &'static str = #name;

            fn build(parts: &mut ::plugins::ui::Parts) -> Self {
                let _ = &parts;
                Self { #(#names: ::plugins::ui::#parts::next(parts, #ids)),* }
            }

            fn finish(self) -> ::std::vec::Vec<::plugins::ui::Part> {
                ::std::vec![#(self.#names.finish()),*]
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_becomes_a_field_of_its_kind() {
        let html = "<div id=\"box\"><!-- <p id=\"no\"/> --><p class='grid=1' id='name'>x</p><input type=\"checkbox\" id=\"still\"/>\
                    <input id=\"word\"/><button data-id=\"x\">Go</button></div><style>#box > p { gap: 1px } </style><img id=\"face\"/>";
        let found: Vec<(String, &str)> = elements(html).into_iter().map(|found| (found.id, found.part)).collect();
        let expected =
            [("box", "SectionPart"), ("name", "TextPart"), ("still", "TogglePart"), ("word", "FieldPart"), ("face", "ImagePart")];
        assert_eq!(found, expected.map(|(id, part)| (id.to_owned(), part)));
    }
}
