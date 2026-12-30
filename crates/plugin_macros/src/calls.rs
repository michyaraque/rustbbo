use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{FnArg, Ident, ItemTrait, Pat, ReturnType, TraitItem, Type, parse_quote};

use crate::names::{docs, is_hidden, pascal, take};

const WHILE_DRAWING: &str = "while_drawing";

enum Taken {
    AsWritten,
    Text,
    Tile,
    Bytes,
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
            Taken::AsWritten | Taken::Bytes => quote!(#name: #given),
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
            Taken::Bytes => quote!(let #name = ::serde_bytes::Bytes::new(#name);),
        }
    }

    fn field(&self) -> TokenStream {
        let Self { name, kept, .. } = self;
        match self.taken {
            Taken::Bytes => quote!(#[serde(with = "serde_bytes")] #name: #kept),
            Taken::AsWritten | Taken::Text | Taken::Tile => quote!(#name: #kept),
        }
    }
}

struct Reply {
    given: Type,
    is_file: bool,
}

impl Reply {
    fn of(output: &ReturnType) -> Self {
        let given = match output {
            ReturnType::Default => parse_quote!(()),
            ReturnType::Type(_, reply) => (**reply).clone(),
        };
        Self { is_file: given == parse_quote!(Option<Vec<u8>>), given }
    }

    fn asked(&self, gate: &Ident, call: &TokenStream) -> TokenStream {
        let request = quote!(crate::guest::request::<crate::permission::gates::#gate, _, _>(&#call));
        if self.is_file {
            quote! {
                let file: Option<::serde_bytes::ByteBuf> = #request;
                file.map(::serde_bytes::ByteBuf::into_vec)
            }
        } else {
            request
        }
    }

    fn answered(&self, answer: &TokenStream) -> TokenStream {
        if self.is_file {
            quote!(crate::wire::encode(&#answer.map(::serde_bytes::ByteBuf::from)))
        } else {
            quote!(crate::wire::encode(&#answer))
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
        bytes if *bytes == parse_quote!(&[u8]) => Taken::Bytes,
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
        let fields = arguments.iter().map(Argument::field);
        let (parameters, taken) = (arguments.iter().map(Argument::parameter), arguments.iter().map(Argument::read));
        let passed = arguments.iter().map(|Argument { name, is_lent, .. }| if *is_lent { quote!(&#name) } else { quote!(#name) });
        let answer = Reply::of(&function.sig.output);
        let reply = &answer.given;
        let is_read = *reply != parse_quote!(());
        let gate = permission.as_ref().map_or_else(|| format_ident!("Free"), Clone::clone);
        variants.push(quote!(#variant { #(#fields),* }));
        let text = method.to_string();
        let title = format!("{handle}.{text}");
        let held = (!is_read && !is_drawn).then(|| {
            quote!(if crate::drawing::leaves_out(#title) {
                return;
            })
        });
        let tracked = if held.is_some() { quote!(#[track_caller]) } else { quote!(#[cfg_attr(not(target_family = "wasm"), track_caller)]) };
        let is_listed = !is_hidden(&function.attrs);
        let seen = if is_listed { quote!(pub) } else { quote!(pub(crate)) };
        let request = answer.asked(&gate, &quote!((crate::api::Area::#handle, #index, #(#names,)*)));
        methods.push(quote! {
            #[doc = #help]
            #[allow(clippy::too_many_arguments)]
            #tracked
            #seen fn #method(&self, #(#parameters),*) -> #reply {
                #held
                #(#taken)*
                #request
            }
        });
        let answered = answer.answered(&quote!(host.#method(#(#passed),*)));
        answers.push(quote!(#call::#variant { #(#names),* } => #answered));
        let need = permission.as_ref().map_or_else(|| quote!(None), |p| quote!(Some(crate::permission::Permission::#p)));
        needs.push(quote!(Self::#variant { .. } => #need));
        reads.push(quote!(Self::#variant { .. } => #is_read));
        let pattern = vec!["{:?}"; names.len()].join(", ");
        let pattern = format!("{handle}.{text}({pattern})");
        written.push(quote!(Self::#variant { #(#names),* } => format!(#pattern, #(#names),*)));
        told.push(quote!(Self::#variant { .. } => crate::wire::decode::<#reply>(reply).map(|reply| format!("{reply:?}"))));
        shapes.push(quote!(shapes.shape::<#reply>(#title)));
        if is_listed {
            rows.push(quote!(crate::api::Entry { name: #text, description: #help, permission: #need }));
        }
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

            pub fn written(&self) -> String {
                match self { #(#written),* }
            }

            pub fn told(&self, reply: &[u8]) -> Option<String> {
                match self { #(#told),* }
            }

            pub fn answer<H: #host + ?Sized>(self, host: &mut H) -> Vec<u8> {
                match self { #(#answers),* }
            }
        }
    })
}
