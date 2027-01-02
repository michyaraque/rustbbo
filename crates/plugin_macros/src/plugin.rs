use proc_macro2::{Ident, TokenStream};
use quote::{quote, quote_spanned};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Expr, ExprLit, Fields, ItemStruct, Lit, LitStr, Path, Token};

use crate::names::take;
use crate::spelling;

fn written(value: &Expr) -> TokenStream {
    let is_text = matches!(value, Expr::Lit(ExprLit { lit: Lit::Str(_), .. }));
    if is_text { quote_spanned!(value.span()=> ::core::convert::From::from(#value)) } else { quote!(#value) }
}

#[derive(Default)]
struct Settings {
    firsts: Vec<TokenStream>,
    saves: Vec<TokenStream>,
    restores: Vec<TokenStream>,
    parts: Vec<Ident>,
    names: Vec<LitStr>,
}

impl Settings {
    fn of(fields: &mut Fields, known: &[&'static str]) -> syn::Result<Self> {
        let mut settings = Self::default();
        let fields = match fields {
            Fields::Named(fields) => fields.named.iter_mut(),
            Fields::Unit => return Ok(settings),
            Fields::Unnamed(fields) => return Err(syn::Error::new_spanned(fields, "give each field a name")),
        };
        for field in fields {
            spelling::check(&field.attrs, known)?;
            let mut marked = |name: &str| if known.contains(&name) { take(&mut field.attrs, name) } else { Vec::new() };
            let first = marked("default").first().map(|a| a.parse_args::<Expr>()).transpose()?;
            let (is_skipped, is_part) = (!marked("skip").is_empty(), !marked("part").is_empty());
            let before = marked("was").iter().map(|a| a.parse_args::<LitStr>()).collect::<syn::Result<Vec<_>>>()?;
            if let Some(name) = before.first().filter(|_| is_skipped) {
                return Err(syn::Error::new_spanned(name, "a field with `#[skip]` is not saved: it has no name to remember"));
            }
            let Some(ident) = field.ident.clone() else { continue };
            let (key, kind) = (ident.to_string(), &field.ty);
            let first = first.map_or_else(|| quote_spanned!(kind.span()=> ::plugins::settings::first::<#kind>()), |value| written(&value));
            settings.firsts.push(quote!(#ident: #first));
            if !is_skipped {
                settings.names.push(LitStr::new(&key, ident.span()));
                settings.names.extend(before.iter().cloned());
            }
            if is_part {
                settings.saves.push(quote!(saved.put_part(#key, &self.#ident)));
                settings.restores.push(quote!(saved.take_part(&[#key, #(#before),*], &mut self.#ident)));
                settings.parts.push(ident);
            } else if !is_skipped {
                settings.saves.push(quote_spanned!(kind.span()=> saved.put::<#kind>(#key, &self.#ident)));
                settings.restores.push(quote!(saved.take(&[#key, #(#before),*], &mut self.#ident)));
            }
        }
        Ok(settings)
    }
}

struct Written {
    name: Ident,
    code: TokenStream,
}

fn part(mut item: ItemStruct) -> syn::Result<Written> {
    let name = item.ident.clone();
    let Settings { firsts, saves, restores, parts, names } = Settings::of(&mut item.fields, &["default", "skip", "part", "was"])?;
    let first = if matches!(item.fields, Fields::Unit) { quote!(Self) } else { quote!(Self { #(#firsts),* }) };
    let missing = |given: TokenStream| quote!(::core::result::Result<#given, ::plugins::actions::Missing>);
    let (nothing, offer) = (missing(quote!(())), missing(quote!(::plugins::actions::Offer)));
    let routed = |method: TokenStream, given: TokenStream, otherwise: TokenStream| {
        quote! {
            use ::plugins::program::probe::*;
            let own = (&Probe::<Self>::NEW).actions().len();
            if action < own {
                return (&mut Handle(self)).#method(action, #given);
            }
            #[allow(unused_variables)]
            let action = action - own;
            #(
                let count = ::plugins::program::Part::count(&self.#parts);
                if action < count {
                    return ::plugins::program::Part::#method(&mut self.#parts, action, #given);
                }
                #[allow(unused_variables)]
                let action = action - count;
            )*
            #otherwise
        }
    };
    let run = routed(quote!(run), quote!(given), quote!(Ok(())));
    let view = routed(quote!(view), quote!(given, ui), quote!(Ok(())));
    let overlay = routed(quote!(overlay), quote!(over), quote!());
    let offered = routed(quote!(offer), quote!(place, given), quote!(Ok(::plugins::actions::Offer::default())));
    let code = quote! {
        #item

        impl ::core::default::Default for #name {
            fn default() -> Self {
                #first
            }
        }

        impl ::plugins::program::Owns<#name> for () {}

        impl ::plugins::program::Part for #name {
            fn waiting() -> &'static ::std::thread::LocalKey<::std::cell::RefCell<::plugins::later::Waiting<Self>>> {
                ::std::thread_local! {
                    static WAITING: ::std::cell::RefCell<::plugins::later::Waiting<#name>> = ::core::default::Default::default();
                }
                &WAITING
            }

            fn wake(&mut self, number: u32) -> bool {
                ::plugins::later::wake(self, number) #(|| ::plugins::program::Part::wake(&mut self.#parts, number))*
            }

            const SAVED: &'static [&'static str] = &[#(#names),*];

            fn save(&self, saved: &mut ::plugins::settings::Saved) {
                let _ = &saved;
                #(#saves;)*
            }

            fn restore(&mut self, saved: &::plugins::settings::Saved) {
                let _ = saved;
                #(#restores;)*
            }

            fn heard(&self) -> ::std::vec::Vec<::plugins::events::EventKind> {
                use ::plugins::program::probe::*;
                ::plugins::program::together((&Probe::<Self>::NEW).heard(), [#(::plugins::program::Part::heard(&self.#parts)),*])
            }

            fn packets(&self) -> ::std::vec::Vec<::plugins::packets::PacketName> {
                use ::plugins::program::probe::*;
                ::plugins::program::together((&Probe::<Self>::NEW).packets(), [#(::plugins::program::Part::packets(&self.#parts)),*])
            }

            fn hear(&mut self, event: &mut ::plugins::events::Packed) {
                use ::plugins::program::probe::*;
                (&mut Handle(self)).hear(event);
                #(if !event.is_cancelled() {
                    ::plugins::program::Part::hear(&mut self.#parts, event);
                })*
            }

            fn count(&self) -> usize {
                use ::plugins::program::probe::*;
                (&Probe::<Self>::NEW).actions().len() #(+ ::plugins::program::Part::count(&self.#parts))*
            }

            fn actions(&self) -> ::std::vec::Vec<::plugins::actions::Action> {
                use ::plugins::program::probe::*;
                #[allow(unused_mut)]
                let mut actions = (&Probe::<Self>::NEW).actions().to_vec();
                #(actions.extend(::plugins::program::Part::actions(&self.#parts));)*
                actions
            }

            fn run(
                &mut self,
                action: usize,
                given: &mut ::plugins::actions::Arguments,
            ) -> ::core::result::Result<(), ::plugins::actions::Halt> {
                #run
            }

            fn view(
                &mut self,
                action: usize,
                given: &mut ::plugins::actions::Arguments,
                ui: &mut ::plugins::ui::Ui,
            ) -> #nothing {
                #view
            }

            fn overlay(&mut self, action: usize, over: &mut ::plugins::overlay::Overlay) {
                #overlay
            }

            fn offer(
                &mut self,
                action: usize,
                place: usize,
                given: &mut ::plugins::actions::Arguments,
            ) -> #offer {
                #offered
            }

            fn tools(&self) -> ::std::vec::Vec<::plugins::tools::ToolSpec> {
                use ::plugins::program::probe::*;
                #[allow(unused_mut)]
                let mut tools = (&Probe::<Self>::NEW).tools();
                #(tools.extend(::plugins::program::Part::tools(&self.#parts));)*
                tools
            }

            fn shared_tools(&self) -> ::std::vec::Vec<::plugins::tools::ToolSpec> {
                use ::plugins::program::probe::*;
                #[allow(unused_mut)]
                let mut tools = (&Probe::<Self>::NEW).shared_tools();
                #(tools.extend(::plugins::program::Part::shared_tools(&self.#parts));)*
                tools
            }

            fn use_tool(
                &mut self,
                name: &str,
                given: &::plugins::tools::ToolGiven,
            ) -> ::core::option::Option<::plugins::tools::Told> {
                use ::plugins::program::probe::*;
                (&mut Handle(self)).use_tool(name, given) #(.or_else(|| ::plugins::program::Part::use_tool(&mut self.#parts, name, given)))*
            }

            fn use_shared_tool(
                &mut self,
                name: &str,
                given: &::plugins::tools::ToolGiven,
            ) -> ::core::option::Option<::plugins::tools::Told> {
                use ::plugins::program::probe::*;
                (&mut Handle(self)).use_shared_tool(name, given) #(.or_else(|| ::plugins::program::Part::use_shared_tool(&mut self.#parts, name, given)))*
            }
        }
    };
    Ok(Written { name, code })
}

pub fn expand_part(options: TokenStream, item: ItemStruct) -> syn::Result<TokenStream> {
    if !options.is_empty() {
        return Err(syn::Error::new_spanned(options, "write it alone: `#[part]`"));
    }
    part(item).map(|written| written.code)
}

const GIVEN: [&str; 6] = ["Debug", "Clone", "PartialEq", "Default", "Serialize", "Deserialize"];

fn check_derives(item: &ItemStruct) -> syn::Result<()> {
    for attribute in item.attrs.iter().filter(|attribute| attribute.path().is_ident("derive")) {
        let derived = attribute.parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated)?;
        let is_given = |path: &&Path| path.segments.last().is_some_and(|name| GIVEN.iter().any(|given| name.ident == given));
        if let Some(path) = derived.iter().find(is_given) {
            return Err(syn::Error::new_spanned(path, "`#[saved]` already gives it this: take it away"));
        }
    }
    Ok(())
}

pub fn expand_saved(options: TokenStream, mut item: ItemStruct) -> syn::Result<TokenStream> {
    if !options.is_empty() {
        return Err(syn::Error::new_spanned(options, "write it alone: `#[saved]`"));
    }
    check_derives(&item)?;
    if let Fields::Unnamed(_) = item.fields {
        return Ok(quote! {
            #[derive(Debug, Clone, PartialEq, Default, ::plugins::serde::Serialize, ::plugins::serde::Deserialize)]
            #[serde(crate = "::plugins::serde")]
            #item
        });
    }
    let Settings { firsts, saves, restores, .. } = Settings::of(&mut item.fields, &["default", "skip", "was"])?;
    let name = &item.ident;
    let first = if matches!(item.fields, Fields::Unit) { quote!(Self) } else { quote!(Self { #(#firsts),* }) };
    Ok(quote! {
        #[derive(Debug, Clone, PartialEq)]
        #item

        impl ::core::default::Default for #name {
            fn default() -> Self {
                #first
            }
        }

        impl ::plugins::settings::Kept for #name {
            fn save(&self, saved: &mut ::plugins::settings::Saved) {
                let _ = &saved;
                #(#saves;)*
            }

            fn restore(&mut self, saved: &::plugins::settings::Saved) {
                let _ = saved;
                #(#restores;)*
            }
        }

        impl ::plugins::serde::Serialize for #name {
            fn serialize<S: ::plugins::serde::Serializer>(&self, serializer: S) -> ::core::result::Result<S::Ok, S::Error> {
                ::plugins::settings::keep(self, serializer)
            }
        }

        impl<'de> ::plugins::serde::Deserialize<'de> for #name {
            fn deserialize<D: ::plugins::serde::Deserializer<'de>>(deserializer: D) -> ::core::result::Result<Self, D::Error> {
                ::plugins::settings::kept(deserializer)
            }
        }
    })
}

pub fn expand(options: TokenStream, item: ItemStruct) -> syn::Result<TokenStream> {
    if !options.is_empty() {
        return Err(syn::Error::new_spanned(options, "the name, the icon and the description of the plugin go in its Cargo.toml"));
    }
    let Written { name, code } = part(item)?;
    Ok(quote! {
        #code

        impl ::plugins::program::Program for #name {}

        ::plugins::export!(#name);
    })
}
