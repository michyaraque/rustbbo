use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, LitStr};

use crate::names::take;

pub fn expand(mut item: DeriveInput) -> syn::Result<TokenStream> {
    let name = item.ident.clone();
    let Data::Enum(data) = &mut item.data else {
        return Err(syn::Error::new(name.span(), "only an enum can be a choice"));
    };
    let (mut choices, mut texts, mut labels) = (Vec::new(), Vec::new(), Vec::new());
    for variant in &mut data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(syn::Error::new_spanned(&variant.fields, "each choice is only a name"));
        }
        let own = take(&mut variant.attrs, "label").first().map(|label| label.parse_args::<LitStr>()).transpose()?;
        let text = variant.ident.to_string();
        choices.push(variant.ident.clone());
        labels.push(own.map_or_else(|| quote!(::plugins::ui::words(#text).into()), |label| quote!(::std::borrow::Cow::Borrowed(#label))));
        texts.push(text);
    }
    if choices.is_empty() {
        return Err(syn::Error::new(name.span(), "there is nothing to choose"));
    }
    Ok(quote! {
        impl ::plugins::ui::Choice for #name {
            const OPTIONS: &'static [Self] = &[#(Self::#choices),*];

            fn label(self) -> ::std::borrow::Cow<'static, str> {
                match self { #(Self::#choices => #labels),* }
            }
        }

        impl ::plugins::serde::Serialize for #name {
            fn serialize<S: ::plugins::serde::Serializer>(&self, serializer: S) -> ::core::result::Result<S::Ok, S::Error> {
                serializer.serialize_str(match self { #(Self::#choices => #texts),* })
            }
        }

        impl<'de> ::plugins::serde::Deserialize<'de> for #name {
            fn deserialize<D: ::plugins::serde::Deserializer<'de>>(deserializer: D) -> ::core::result::Result<Self, D::Error> {
                let text = <::std::string::String as ::plugins::serde::Deserialize>::deserialize(deserializer)?;
                match text.as_str() {
                    #(#texts => Ok(Self::#choices),)*
                    _ => Err(<D::Error as ::plugins::serde::de::Error>::custom("another choice")),
                }
            }
        }
    })
}
