use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{FnArg, ImplItem, ImplItemFn, ItemImpl, Path, Signature, Token, parse_quote};

use crate::names::{pascal, take};
use crate::spelling;

const LISTED: &str = "packets";
const DIRECTIONS: [(&str, &str); 2] = [("packet_in", "In"), ("packet_out", "Out")];

fn packets(item: &mut ItemImpl) -> syn::Result<Vec<TokenStream>> {
    let mut listed = Vec::new();
    for item in &mut item.items {
        let ImplItem::Fn(function) = item else { continue };
        let lists = take(&mut function.attrs, LISTED);
        let direction = DIRECTIONS.iter().find(|(event, _)| function.sig.ident == event);
        match (lists.as_slice(), direction) {
            ([], None) => {}
            ([], Some(_)) => {
                let help = "say which ones you want over it: `#[packets(Incoming::Chat)]`";
                return Err(syn::Error::new_spanned(&function.sig, help));
            }
            ([list, ..], None) => return Err(syn::Error::new_spanned(list, "it goes over `packet_in` or `packet_out`")),
            (lists, Some((_, direction))) => {
                let direction = format_ident!("{direction}");
                for list in lists {
                    let names = list.parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated)?;
                    listed.extend(names.iter().map(|name| quote!(::plugins::packets::PacketName::#direction(#name))));
                }
            }
        }
    }
    Ok(listed)
}

fn known(item: &ItemImpl) -> syn::Result<()> {
    for entry in &item.items {
        let ImplItem::Fn(ImplItemFn { sig: Signature { ident, .. }, .. }) = entry else { continue };
        let name = ident.to_string();
        if spelling::events().all(|event| event != name) {
            let meant = spelling::meant(&name, spelling::events()).map(|event| format!(": did you mean `{event}`?")).unwrap_or_default();
            let help = "The editor shows them all inside `impl Events for …`; other methods go in an `impl` of their own";
            return Err(syn::Error::new(ident.span(), format!("there is no event `{name}`{meant}\n{help}")));
        }
    }
    Ok(())
}

/// Lets an event leave out what it receives when it does not look at it: `fn started(&mut self)`.
fn complete(item: &mut ItemImpl) {
    for entry in &mut item.items {
        let ImplItem::Fn(function) = entry else { continue };
        let is_alone = matches!(function.sig.inputs.first(), Some(FnArg::Receiver(_))) && function.sig.inputs.len() == 1;
        let Some(received) = is_alone.then(|| spelling::received(&function.sig.ident.to_string())).flatten() else { continue };
        let (lent, kind) = (received.mutability, received.elem);
        function.sig.inputs.push(parse_quote!(_: &#lent ::plugins::prelude::#kind));
    }
}

pub fn expand(mut item: ItemImpl) -> syn::Result<TokenStream> {
    let is_events = item.trait_.as_ref().and_then(|(_, path, _)| path.segments.last()).is_some_and(|name| name.ident == "Events");
    if !is_events {
        return Err(syn::Error::new_spanned(&item.self_ty, "write it as `impl Events for …`"));
    }
    known(&item)?;
    complete(&mut item);
    let packets = packets(&mut item)?;
    let plugin = &item.self_ty;
    let methods = item.items.iter().filter_map(|item| match item {
        ImplItem::Fn(function) => Some(&function.sig.ident),
        _ => None,
    });
    let (methods, heard): (Vec<_>, Vec<_>) = methods.map(|method| (method, pascal(method))).unzip();
    let kind = format_ident!("EventKind");
    Ok(quote! {
        #item

        impl ::plugins::events::OnlyOneEventsForEachStruct for #plugin {
            const HEARD: &'static [::plugins::events::#kind] = &[#(::plugins::events::#kind::#heard),*];
            const PACKETS: &'static [::plugins::packets::PacketName] = &[#(#packets),*];

            fn hear(&mut self, event: &mut ::plugins::events::Packed) {
                let _ = &event;
                #(if event.kind() == ::plugins::events::#kind::#heard {
                    return event.pass(|message| ::plugins::events::Events::#methods(self, message));
                })*
            }
        }
    })
}
