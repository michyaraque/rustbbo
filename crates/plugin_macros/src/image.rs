use proc_macro2::TokenStream;
use quote::quote;
use syn::LitStr;

use crate::files;

const FOLDER: &str = "images";

pub fn expand(name: &LitStr) -> syn::Result<TokenStream> {
    files::find(name, FOLDER)?;
    Ok(quote!(::plugins::ui::Image::own(#name)))
}
