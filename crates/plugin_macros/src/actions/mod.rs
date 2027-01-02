mod options;
mod place;

use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{FnArg, Ident, ImplItem, ImplItemFn, ItemImpl, LitStr, Pat, PatType, Stmt, Type, parse_quote};

use self::place::{Spot, place};
use crate::given;
use crate::names::{docs, take};
use crate::spelling;
use crate::tool;

const PLACES: [&str; 10] = ["key", "command", "menu", "toolbar", "every", "window", "tab", "settings", "panel", "overlay"];
const QUESTIONS: [&str; 2] = ["confirm", "ask"];
const VIEWS: [&str; 4] = ["window", "tab", "settings", "panel"];
const OVERLAY: &str = "overlay";
const PANEL: &str = "panel";
const MENU: &str = "menu";
const WINDOW: &str = "window";
const TOOL: &str = "tool";

fn shared_tool(attribute: &syn::Attribute) -> syn::Result<bool> {
    let syn::Meta::List(list) = &attribute.meta else {
        return Ok(false);
    };
    if list.tokens.is_empty() {
        return Ok(false);
    }
    let flag =
        syn::parse2::<Ident>(list.tokens.clone()).map_err(|_| syn::Error::new_spanned(list, "write `#[tool]` or `#[tool(shared)]`"))?;
    if flag != "shared" {
        return Err(syn::Error::new_spanned(flag, "write `#[tool]` or `#[tool(shared)]`"));
    }
    Ok(true)
}

fn question(function: &mut ImplItemFn, name: &str) -> syn::Result<LitStr> {
    let found = take(&mut function.attrs, name);
    found
        .first()
        .map(|attribute| attribute.parse_args::<LitStr>())
        .transpose()
        .map(|text| text.unwrap_or_else(|| LitStr::new("", function.sig.ident.span())))
}

fn arguments(function: &ImplItemFn) -> impl Iterator<Item = &PatType> {
    function.sig.inputs.iter().filter_map(|input| if let FnArg::Typed(typed) = input { Some(typed) } else { None })
}

fn taken(function: &ImplItemFn, after: usize) -> impl Iterator<Item = TokenStream> + '_ {
    arguments(function).map(|typed| &typed.ty).skip(after).map(|kind| quote_spanned!(kind.span()=> given.take::<#kind>()?))
}

fn asked(function: &ImplItemFn) -> Vec<TokenStream> {
    let mut taken: Vec<TokenStream> = taken(function, 0).collect();
    if let (Some(last), Some(FnArg::Typed(typed))) = (taken.last_mut(), function.sig.inputs.last()) {
        let kind = &typed.ty;
        *last = quote_spanned!(kind.span()=> given.take_asked::<#kind>()?);
    }
    taken
}

fn parameters(function: &ImplItemFn, after: usize) -> syn::Result<TokenStream> {
    let names = argument_names(function)?.into_iter().skip(after).map(|name| quote!(#name).to_string());
    let parameters = names.zip(arguments(function).map(|typed| &typed.ty).skip(after)).map(|(name, kind)| {
        quote_spanned!(kind.span()=> ::plugins::actions::Parameter {
            name: ::std::borrow::Cow::Borrowed(#name),
            asks: <#kind as ::plugins::actions::Given>::ASKS,
            is_optional: <#kind as ::plugins::actions::Given>::IS_OPTIONAL,
        })
    });
    Ok(quote!(#(#parameters),*))
}

fn argument_names(function: &ImplItemFn) -> syn::Result<Vec<Pat>> {
    arguments(function)
        .map(|typed| match typed.pat.as_ref() {
            Pat::Ident(name) => {
                let name = &name.ident;
                Ok(parse_quote!(#name))
            }
            Pat::Wild(nothing) => Ok(Pat::Wild(nothing.clone())),
            other => Err(syn::Error::new_spanned(other, "name the argument")),
        })
        .collect()
}

fn gives_something(places: &[(&str, syn::Attribute)]) -> bool {
    let is = |kind: &str| places.iter().any(|(place, _)| *place == kind);
    is(PANEL) || (is(MENU) && places.iter().all(|(place, _)| matches!(*place, MENU | WINDOW)))
}

fn mentions(tokens: TokenStream, name: &Ident) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(word) => word == *name,
        TokenTree::Group(group) => mentions(group.stream(), name),
        _ => false,
    })
}

fn count_as_used(function: &mut ImplItemFn, spots: &[Spot]) {
    let names =
        arguments(function).filter_map(|typed| if let Pat::Ident(name) = typed.pat.as_ref() { Some(name.ident.clone()) } else { None });
    let is_asked = |name: &Ident| spots.iter().filter_map(|spot| spot.condition.as_ref()).any(|asked| mentions(quote!(#asked), name));
    let used: Vec<Stmt> = names.filter(is_asked).map(|name| parse_quote!(let _ = &#name;)).collect();
    function.block.stmts.splice(0..0, used);
}

fn refuse_event(owner: &str, function: &ImplItemFn) -> syn::Result<()> {
    let name = function.sig.ident.to_string();
    let Some(event) = spelling::received(&name) else { return Ok(()) };
    let receives_it = arguments(function).any(|typed| matches!(typed.ty.as_ref(), Type::Reference(lent) if lent.elem == event.elem));
    if !receives_it {
        return Ok(());
    }
    let help = format!("`{name}` is an event: move it to `#[events] impl Events for {owner} {{ … }}`");
    Err(syn::Error::new(function.sig.ident.span(), help))
}

#[derive(Default)]
struct Written {
    actions: Vec<TokenStream>,
    runs: Vec<TokenStream>,
    views: Vec<TokenStream>,
    overlays: Vec<TokenStream>,
    offers: Vec<TokenStream>,
    handles: Vec<TokenStream>,
    tools: Vec<TokenStream>,
    shared: Vec<TokenStream>,
}

impl Written {
    fn offers(&mut self, index: usize, spots: &[Spot], function: &ImplItemFn, drawn_in: usize) -> syn::Result<Vec<u32>> {
        let mut asked = Vec::new();
        for (at, spot) in spots.iter().enumerate().filter(|(_, spot)| spot.is_asked()) {
            let names: Vec<Pat> = argument_names(function)?.into_iter().skip(drawn_in).collect();
            let types = arguments(function).skip(drawn_in).map(|typed| &typed.ty);
            let shown = spot.condition.as_ref().map_or_else(|| quote!(true), |condition| quote!(#condition));
            let count = spot.count.as_ref().map_or_else(|| quote!(0), |count| quote!((#count) as u32));
            let active = spot.active.as_ref().map_or_else(|| quote!(false), |active| quote!(#active));
            let bound = spot.condition.as_ref().map(|_| quote!(#(#[allow(unused_variables)] let #names: #types = given.take()?;)*));
            self.offers.push(quote!((#index, #at) => {
                #bound
                ::plugins::actions::Offer { is_shown: #shown, is_active: #active, count: #count }
            }));
            asked.push(at as u32);
        }
        Ok(asked)
    }

    fn handle(&mut self, method: &Ident, name: &str) {
        let handle = format_ident!("{}", method.to_string().to_uppercase(), span = method.span());
        self.handles.push(quote! {
            #[allow(dead_code)]
            pub const #handle: ::plugins::windows::Opener = ::plugins::windows::Opener::new(#name);
        });
    }

    fn add(&mut self, owner: &str, function: &mut ImplItemFn) -> syn::Result<()> {
        refuse_event(owner, function)?;
        spelling::check(&function.attrs, &[PLACES.as_slice(), &QUESTIONS, &[TOOL]].concat())?;
        let tool_attrs = take(&mut function.attrs, TOOL);
        let is_tool = !tool_attrs.is_empty();
        let is_shared = tool_attrs.iter().try_fold(false, |_, attribute| shared_tool(attribute))?;
        if is_tool {
            let written = tool::written(function)?;
            self.tools.push(written.clone());
            if is_shared {
                self.shared.push(written);
            }
        }
        let found: Vec<_> = PLACES.iter().flat_map(|kind| take(&mut function.attrs, kind).into_iter().map(move |a| (*kind, a))).collect();
        if found.is_empty() {
            let question = function.attrs.iter().find(|attribute| QUESTIONS.iter().any(|name| attribute.path().is_ident(name)));
            return question.map_or(Ok(()), |question| {
                Err(syn::Error::new_spanned(question, "it goes over a method that has a place, such as `#[command(\"name\")]`"))
            });
        }
        if !matches!(function.sig.receiver(), Some(receiver) if receiver.reference.is_some()) {
            let help = format!("the method of a place works on the plugin: write `fn {}(&mut self, …)`", function.sig.ident);
            return Err(syn::Error::new_spanned(
                &function.sig,
                help.replace(", …", if function.sig.inputs.is_empty() { "" } else { ", …" }),
            ));
        }
        let (confirm, ask) = (question(function, "confirm")?, question(function, "ask")?);
        let is_overlay = found.iter().any(|(kind, _)| *kind == OVERLAY);
        if !is_overlay {
            given::check(&function.sig, &found, !ask.value().is_empty())?;
        }
        let spots = found.iter().map(|(kind, attribute)| place(kind, attribute)).collect::<syn::Result<Vec<_>>>()?;
        let (index, help) = (self.actions.len(), docs(&function.attrs));
        let method = function.sig.ident.clone();
        let name = format!("{owner}::{method}");
        let is_view = found.iter().any(|(kind, _)| VIEWS.contains(kind));
        let count = arguments(function).count();
        if is_overlay {
            if count != 1 || found.len() != 1 {
                return Err(syn::Error::new_spanned(
                    &function.sig,
                    "an overlay is written alone, as `fn name(&mut self, over: &mut Overlay)`",
                ));
            }
            self.overlays.push(quote!(#index => self.#method(over)));
        } else if is_view {
            if count == 0 {
                return Err(syn::Error::new_spanned(&function.sig, "a view is written as `fn name(&mut self, ui: &mut Ui)`"));
            }
            if let Some(extra) = function.sig.inputs.iter().nth(2).filter(|_| !gives_something(&found)) {
                let help = "a window is only given the `Ui`, unless all that opens it is a `#[menu(…)]`: ask for the rest inside it, such as `Users.selected()`";
                return Err(syn::Error::new_spanned(extra, help));
            }
            let taken = taken(function, 1);
            self.views.push(quote!(#index => self.#method(ui, #(#taken),*)));
            self.handle(&method, &name);
        } else {
            if count == 0 && !ask.value().is_empty() {
                return Err(syn::Error::new(ask.span(), "the method has to receive what is written: `fn name(&mut self, text: String)`"));
            }
            let taken = if ask.value().is_empty() { taken(function, 0).collect() } else { asked(function) };
            let names: Vec<Ident> = (0..taken.len()).map(|at| format_ident!("given_{at}")).collect();
            let sure = (!confirm.value().is_empty()).then(|| quote!(given.confirmed()?;));
            self.runs.push(quote!(#index => {
                #(let #names = #taken;)*
                #sure
                self.#method(#(#names),*);
            }));
        }
        let drawn_in = usize::from(is_view || is_overlay);
        let asked = self.offers(index, &spots, function, drawn_in)?;
        let parameters = parameters(function, drawn_in)?;
        count_as_used(function, &spots);
        let (method, places) = (method.to_string(), spots.iter().map(|spot| &spot.place));
        self.actions.push(quote!(::plugins::actions::Action {
            owner: ::std::borrow::Cow::Borrowed(#owner),
            name: ::std::borrow::Cow::Borrowed(#method),
            help: ::std::borrow::Cow::Borrowed(#help),
            confirm: ::std::borrow::Cow::Borrowed(#confirm),
            ask: ::std::borrow::Cow::Borrowed(#ask),
            places: ::std::borrow::Cow::Borrowed(&[#(#places),*]),
            asked: ::std::borrow::Cow::Borrowed(&[#(#asked),*]),
            parameters: ::std::borrow::Cow::Borrowed(&[#parameters]),
        }));
        Ok(())
    }
}

pub fn expand(mut item: ItemImpl) -> syn::Result<TokenStream> {
    let plugin = item.self_ty.clone();
    let (mut written, owner) = (Written::default(), quote!(#plugin).to_string());
    for entry in &mut item.items {
        if let ImplItem::Fn(function) = entry {
            written.add(&owner, function)?;
        }
    }
    let Written { actions, runs, views, overlays, offers, handles, tools, shared } = written;
    let missing = quote!(::core::result::Result<(), ::plugins::actions::Missing>);
    let halted = quote!(::core::result::Result<(), ::plugins::actions::Halt>);
    Ok(quote! {
        #item

        impl #plugin {
            #(#handles)*
        }

        impl ::plugins::actions::OnlyOneActionsForEachStruct for #plugin {
            const ACTIONS: &'static [::plugins::actions::Action] = &[#(#actions),*];
            const TOOLS: &'static [::plugins::tools::Tool<Self>] = &[#(#tools),*];
            const SHARED_TOOLS: &'static [::plugins::tools::Tool<Self>] = &[#(#shared),*];

            fn run(&mut self, action: usize, given: &mut ::plugins::actions::Arguments) -> #halted {
                let _ = &given;
                match action {
                    #(#runs)*
                    _ => {}
                }
                Ok(())
            }

            #[allow(clippy::unit_arg)]
            fn view(&mut self, action: usize, given: &mut ::plugins::actions::Arguments, ui: &mut ::plugins::ui::Ui) -> #missing {
                let _ = (&given, &ui);
                match action {
                    #(#views,)*
                    _ => {}
                }
                Ok(())
            }

            fn overlay(&mut self, action: usize, over: &mut ::plugins::overlay::Overlay) {
                let _ = &over;
                match action {
                    #(#overlays,)*
                    _ => {}
                }
            }

            fn offer(
                &mut self,
                action: usize,
                place: usize,
                given: &mut ::plugins::actions::Arguments,
            ) -> ::core::result::Result<::plugins::actions::Offer, ::plugins::actions::Missing> {
                let _ = &given;
                Ok(match (action, place) {
                    #(#offers)*
                    _ => ::plugins::actions::Offer::default(),
                })
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::shared_tool;

    #[test]
    fn a_tool_is_shared_only_when_it_says_shared() {
        let shared: syn::Attribute = syn::parse_quote!(#[tool(shared)]);
        let private: syn::Attribute = syn::parse_quote!(#[tool]);
        let wrong: syn::Attribute = syn::parse_quote!(#[tool(shred)]);
        assert!(shared_tool(&shared).expect("shared is accepted"));
        assert!(!shared_tool(&private).expect("a plain tool is accepted"));
        assert!(shared_tool(&wrong).is_err(), "a wrong word is not taken for shared");
    }
}
