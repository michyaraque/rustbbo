use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{FnArg, Ident, ItemTrait, Pat, ReturnType, TraitItem, Type, parse_quote};

use crate::names::{docs, pascal, take};

/// Marks an order that can be given each time a window is drawn, because giving it again changes nothing: it is about how the
/// client looks, or asks for something to show. The others need somebody to do something.
const WHILE_DRAWING: &str = "while_drawing";

/// How whoever writes a plugin gives an argument.
enum Taken {
    /// As it is written in the table.
    AsWritten,
    /// Anything that can be written: a text, a `format!(…)`, a number…
    Text,
    /// A `Tile` or its two numbers: `(4, 7)`.
    Tile,
}

struct Argument {
    name: Ident,
    given: Type,
    kept: Type,
    is_lent: bool,
    taken: Taken,
}

impl Argument {
    fn parameter(&self) -> TokenStream {
        let Self { name, given, .. } = self;
        match self.taken {
            Taken::AsWritten => quote!(#name: #given),
            Taken::Text => quote!(#name: impl ::std::string::ToString),
            Taken::Tile => quote!(#name: impl ::core::convert::Into<#given>),
        }
    }

    fn read(&self) -> TokenStream {
        let Self { name, given, .. } = self;
        match self.taken {
            Taken::AsWritten => TokenStream::new(),
            Taken::Text => quote!(let #name = #name.to_string();),
            Taken::Tile => quote!(let #name: #given = #name.into();),
        }
    }
}

fn argument(input: &FnArg) -> syn::Result<Argument> {
    let FnArg::Typed(typed) = input else { return Err(syn::Error::new_spanned(input, "unexpected self")) };
    let Pat::Ident(name) = typed.pat.as_ref() else { return Err(syn::Error::new_spanned(&typed.pat, "name the argument")) };
    let given = (*typed.ty).clone();
    let (kept, is_lent) = match &given {
        Type::Reference(lent) if *lent.elem == parse_quote!(str) => (parse_quote!(String), true),
        Type::Reference(lent) => match lent.elem.as_ref() {
            Type::Slice(slice) => {
                let item = &slice.elem;
                (parse_quote!(Vec<#item>), true)
            }
            single => (single.clone(), true),
        },
        _ => (given.clone(), false),
    };
    let taken = match &given {
        Type::Reference(lent) if *lent.elem == parse_quote!(str) => Taken::Text,
        tile if *tile == parse_quote!(Tile) => Taken::Tile,
        _ => Taken::AsWritten,
    };
    Ok(Argument { name: name.ident.clone(), given, kept, is_lent, taken })
}

pub fn expand(handle: &Ident, mut item: ItemTrait) -> syn::Result<TokenStream> {
    let host = item.ident.clone();
    let call = format_ident!("{handle}Call");
    let about = docs(&item.attrs);
    let is_all_drawn = !take(&mut item.attrs, WHILE_DRAWING).is_empty();
    let (mut variants, mut methods, mut answers, mut needs, mut reads, mut rows) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    let (mut written, mut told, mut shapes) = (Vec::new(), Vec::new(), Vec::new());
    for (index, entry) in (0u32..).zip(&mut item.items) {
        let TraitItem::Fn(function) = entry else { return Err(syn::Error::new_spanned(entry, "only calls are allowed here")) };
        let permission = take(&mut function.attrs, "needs").first().map(|a| a.parse_args::<Ident>()).transpose()?;
        let is_drawn = !take(&mut function.attrs, WHILE_DRAWING).is_empty() || is_all_drawn;
        let help = docs(&function.attrs);
        if help.is_empty() {
            return Err(syn::Error::new_spanned(&function.sig, "describe the call: the editor shows it"));
        }
        let (method, variant) = (&function.sig.ident, pascal(&function.sig.ident));
        let arguments = function.sig.inputs.iter().skip(1).map(argument).collect::<syn::Result<Vec<_>>>()?;
        let names: Vec<_> = arguments.iter().map(|a| &a.name).collect();
        let kept: Vec<_> = arguments.iter().map(|a| &a.kept).collect();
        let (parameters, taken) = (arguments.iter().map(Argument::parameter), arguments.iter().map(Argument::read));
        let passed = arguments.iter().map(|Argument { name, is_lent, .. }| if *is_lent { quote!(&#name) } else { quote!(#name) });
        let reply: Type = match &function.sig.output {
            ReturnType::Default => parse_quote!(()),
            ReturnType::Type(_, reply) => (**reply).clone(),
        };
        let is_read = reply != parse_quote!(());
        let gate = permission.as_ref().map_or_else(|| format_ident!("Free"), Clone::clone);
        variants.push(quote!(#variant { #(#names: #kept),* }));
        let text = method.to_string();
        let title = format!("{handle}.{text}");
        let held = (!is_read && !is_drawn).then(|| {
            quote!(if crate::drawing::leaves_out(#title) {
                return;
            })
        });
        let tracked = if held.is_some() { quote!(#[track_caller]) } else { quote!(#[cfg_attr(not(target_family = "wasm"), track_caller)]) };
        methods.push(quote! {
            #[doc = #help]
            #[allow(clippy::too_many_arguments)]
            #tracked
            pub fn #method(&self, #(#parameters),*) -> #reply {
                #held
                #(#taken)*
                crate::guest::request::<crate::permission::gates::#gate, _, _>(&(crate::api::Area::#handle, #index, #(#names,)*))
            }
        });
        answers.push(quote!(#call::#variant { #(#names),* } => crate::wire::encode(&host.#method(#(#passed),*))));
        let need = permission.as_ref().map_or_else(|| quote!(None), |p| quote!(Some(crate::permission::Permission::#p)));
        needs.push(quote!(Self::#variant { .. } => #need));
        reads.push(quote!(Self::#variant { .. } => #is_read));
        let pattern = vec!["{:?}"; names.len()].join(", ");
        let pattern = format!("{handle}.{text}({pattern})");
        written.push(quote!(Self::#variant { #(#names),* } => format!(#pattern, #(#names),*)));
        told.push(quote!(Self::#variant { .. } => crate::wire::decode::<#reply>(reply).map(|reply| format!("{reply:?}"))));
        shapes.push(quote!(shapes.shape::<#reply>(#title)));
        rows.push(quote!(crate::api::Entry { name: #text, description: #help, permission: #need }));
    }
    Ok(quote! {
        #item

        #[doc = #about]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct #handle;

        impl #handle {
            #(#methods)*
        }

        #[doc(hidden)]
        #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
        pub enum #call {
            #(#variants),*
        }

        impl #call {
            pub const ENTRIES: &'static [crate::api::Entry] = &[#(#rows),*];

            pub fn permission(&self) -> Option<crate::permission::Permission> {
                match self { #(#needs),* }
            }

            pub fn is_read(&self) -> bool {
                match self { #(#reads),* }
            }

            #[doc(hidden)]
            pub fn replies(shapes: &mut impl crate::wire::Shapes) {
                #(#shapes;)*
            }

            /// How a plugin writes it.
            pub fn written(&self) -> String {
                match self { #(#written),* }
            }

            /// How its answer reads.
            pub fn told(&self, reply: &[u8]) -> Option<String> {
                match self { #(#told),* }
            }

            pub fn answer<H: #host + ?Sized>(self, host: &mut H) -> Vec<u8> {
                match self { #(#answers),* }
            }
        }
    })
}
