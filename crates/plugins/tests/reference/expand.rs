//! The items that the small macros of the crate write for a list of types: `clicks! { Click, DoubleClick }`.

use std::collections::BTreeMap;

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use syn::parse::{ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::{Attribute, Ident, Item, Token};

/// What each macro of a file repeats for every name it is given.
#[derive(Default)]
pub struct Macros(BTreeMap<String, TokenStream>);

fn is_mark(tree: Option<&TokenTree>, mark: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == mark)
}

fn group(tree: Option<&TokenTree>, delimiter: Delimiter) -> Option<&Group> {
    if let Some(TokenTree::Group(group)) = tree { Some(group).filter(|group| group.delimiter() == delimiter) } else { None }
}

/// The body of `(…) => { $( body )* }`.
fn repeated(rules: TokenStream) -> Option<TokenStream> {
    let rules: Vec<TokenTree> = rules.into_iter().collect();
    let body: Vec<TokenTree> = group(rules.get(3), Delimiter::Brace)?.stream().into_iter().collect();
    let is_only_that = is_mark(body.first(), '$') && is_mark(body.get(2), '*') && body.len() == 3;
    group(body.get(1), Delimiter::Parenthesis).filter(|_| is_only_that).map(Group::stream)
}

/// Writes the name where the macro says `$name`, and the lines about it where it says `$(…)*`.
fn filled(body: TokenStream, name: &TokenStream, about: &TokenStream) -> TokenStream {
    let mut out = TokenStream::new();
    let mut trees = body.into_iter().peekable();
    while let Some(tree) = trees.next() {
        match tree {
            TokenTree::Punct(punct) if punct.as_char() == '$' => match trees.next() {
                Some(TokenTree::Group(_)) => {
                    trees.next_if(|tree| is_mark(Some(tree), '*'));
                    out.extend(about.clone());
                }
                _ => out.extend(name.clone()),
            },
            TokenTree::Group(group) => {
                let mut inside = Group::new(group.delimiter(), filled(group.stream(), name, about));
                inside.set_span(group.span());
                out.extend([TokenTree::Group(inside)]);
            }
            other => out.extend([other]),
        }
    }
    out
}

fn names(input: ParseStream) -> syn::Result<Punctuated<(Vec<Attribute>, Ident), Token![,]>> {
    Punctuated::parse_terminated_with(input, |input| Ok((Attribute::parse_outer(input)?, input.parse()?)))
}

fn tokens_about(attributes: &[Attribute], all: &TokenStream, name: &Ident) -> TokenStream {
    let count = attributes.len() * 2;
    let trees: Vec<TokenTree> = all.clone().into_iter().collect();
    let at = trees.iter().position(|tree| matches!(tree, TokenTree::Ident(found) if found == name)).unwrap_or_default();
    trees[at.saturating_sub(count)..at].iter().cloned().collect()
}

impl Macros {
    /// Keeps the macro, or gives what it writes when it is one of those kept before.
    pub fn follow(&mut self, item: &syn::ItemMacro) -> Vec<Item> {
        if let Some(name) = &item.ident {
            self.0.extend(repeated(item.mac.tokens.clone()).map(|body| (name.to_string(), body)));
            return Vec::new();
        }
        let body = item.mac.path.get_ident().and_then(|name| self.0.get(&name.to_string()));
        let Some((body, names)) = body.zip(names.parse2(item.mac.tokens.clone()).ok()) else { return Vec::new() };
        let written = names.iter().map(|(attributes, name)| {
            let about = tokens_about(attributes, &item.mac.tokens, name);
            filled(body.clone(), &TokenTree::Ident(name.clone()).into(), &about)
        });
        written.filter_map(|tokens| syn::parse2::<syn::File>(tokens).ok()).flat_map(|file| file.items).collect()
    }
}
