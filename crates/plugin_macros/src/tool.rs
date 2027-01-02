use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Fields, FnArg, Ident, ImplItemFn, Pat, Type};

use crate::names::docs;

fn field(name: &Ident, kind: &Type, help: &str) -> TokenStream {
    let text = name.to_string();
    let text = text.trim_start_matches('_');
    quote_spanned!(kind.span()=> ::plugins::tools::ToolField {
        name: #text,
        help: #help,
        schema: <#kind as ::plugins::tools::ToolInput>::schema,
        is_optional: <#kind as ::plugins::tools::ToolInput>::IS_OPTIONAL,
    })
}

fn built(function: &ImplItemFn) -> syn::Result<TokenStream> {
    let method = &function.sig.ident;
    let help = docs(&function.attrs);
    if help.is_empty() {
        return Err(syn::Error::new(method.span(), "write a line with `///` over the tool: it is how the AI knows what it does"));
    }
    if !matches!(function.sig.receiver(), Some(receiver) if receiver.reference.is_some()) {
        return Err(syn::Error::new_spanned(&function.sig, format!("a tool works on the plugin: write `fn {method}(&mut self)`")));
    }
    let (mut fields, mut taken) = (Vec::new(), Vec::new());
    for input in &function.sig.inputs {
        let FnArg::Typed(typed) = input else { continue };
        let (Pat::Ident(name), kind) = (typed.pat.as_ref(), typed.ty.as_ref()) else {
            return Err(syn::Error::new_spanned(&typed.pat, "name the argument: the AI gives each one by its name"));
        };
        let text = name.ident.to_string();
        let text = text.trim_start_matches('_');
        fields.push(field(&name.ident, kind, ""));
        taken.push(quote_spanned!(kind.span()=> given.take::<#kind>(#text)?));
    }
    let name = method.to_string();
    let output = function.sig.output.span();
    let told = quote_spanned!(output=> ::plugins::tools::Outcome(answer).told());
    Ok(quote!(::plugins::tools::Tool {
        name: #name,
        help: #help,
        fields: &[#(#fields),*],
        run: |plugin, given| {
            #[allow(unused_imports)]
            use ::plugins::tools::{TellsPoll, TellsPollOfResult, TellsResult, TellsValue};
            let _ = given;
            #[allow(clippy::let_unit_value)]
            let answer = plugin.#method(#(#taken),*);
            ::core::result::Result::Ok(#told)
        },
    }))
}

pub fn written(function: &ImplItemFn) -> syn::Result<TokenStream> {
    built(function)
}
pub fn expand_input(item: &DeriveInput) -> syn::Result<TokenStream> {
    let name = &item.ident;
    let Data::Struct(data) = &item.data else {
        return Err(syn::Error::new(name.span(), "only a struct: an enum the AI chooses from has `#[derive(Choice)]`"));
    };
    let Fields::Named(named) = &data.fields else {
        return Err(syn::Error::new_spanned(&data.fields, "give each field a name: the AI gives each one by its name"));
    };
    let parts = named.named.iter().filter_map(|part| Some((part.ident.as_ref()?, &part.ty, docs(&part.attrs))));
    let (fields, taken): (Vec<_>, Vec<_>) = parts
        .map(|(ident, kind, help)| {
            let text = ident.to_string();
            (field(ident, kind, &help), quote_spanned!(kind.span()=> #ident: given.take::<#kind>(#text)?))
        })
        .unzip();
    Ok(quote! {
        impl ::plugins::tools::ToolInput for #name {
            fn schema() -> ::plugins::tools::Schema {
                ::plugins::tools::object(&[#(#fields),*])
            }

            fn read(value: &::plugins::tools::Schema) -> ::core::result::Result<Self, ::std::string::String> {
                let given = ::plugins::tools::ToolGiven::of(value)?;
                let _ = &given;
                ::core::result::Result::Ok(Self { #(#taken),* })
            }
        }
    })
}
