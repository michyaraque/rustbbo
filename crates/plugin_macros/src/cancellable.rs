use proc_macro2::TokenStream;
use quote::quote;
use syn::{Fields, ItemStruct, Type, parse_quote};

pub fn expand(mut item: ItemStruct) -> syn::Result<TokenStream> {
    let name = item.ident.clone();
    let Fields::Named(fields) = &mut item.fields else {
        return Err(syn::Error::new(name.span(), "an event needs named fields"));
    };
    let (names, types): (Vec<_>, Vec<_>) = fields.named.iter().map(|f| (f.ident.clone(), f.ty.clone())).unzip();
    fields.named.push(parse_quote!(cancelled: bool));
    let tile: Type = parse_quote!(Tile);
    let given = types.iter().map(|kind| if *kind == tile { quote!(impl Into<Tile>) } else { quote!(#kind) });
    let kept = names.iter().zip(&types).map(|(name, kind)| if *kind == tile { quote!(#name: #name.into()) } else { quote!(#name) });
    Ok(quote! {
        #item

        impl #name {
            #[doc(hidden)]
            #[allow(clippy::too_many_arguments)]
            pub fn new(#(#names: #given),*) -> Self {
                Self { #(#kept,)* cancelled: false }
            }

            /// Stops it: it does not happen, and the plugins after this one do not hear of it.
            pub fn cancel(&mut self) {
                self.cancelled = true;
            }
        }

        impl crate::events::Cancel for #name {
            fn is_cancelled(&self) -> bool {
                self.cancelled
            }
        }
    })
}
