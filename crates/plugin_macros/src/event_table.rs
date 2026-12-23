use proc_macro2::TokenStream;
use quote::quote;
use syn::{FnArg, ItemTrait, TraitItem, Type};

use crate::names::{docs, pascal, take};

struct Row {
    method: syn::Ident,
    kind: syn::Ident,
    message: Type,
    is_changed: bool,
    permission: Option<syn::Ident>,
    help: String,
    /// Several of them travel together, as its message says.
    is_joined: bool,
}

fn row(item: &mut TraitItem) -> syn::Result<Row> {
    let TraitItem::Fn(function) = item else { return Err(syn::Error::new_spanned(item, "only events are allowed here")) };
    let Some(FnArg::Typed(argument)) = function.sig.inputs.iter().nth(1) else {
        return Err(syn::Error::new_spanned(&function.sig, "an event receives what happened"));
    };
    let Type::Reference(message) = argument.ty.as_ref() else {
        return Err(syn::Error::new_spanned(
            &argument.ty,
            "write `&Type` for what already happened and `&mut Type` for what can be changed",
        ));
    };
    let (kind, message, is_changed) = (pascal(&function.sig.ident), (*message.elem).clone(), message.mutability.is_some());
    let permission = take(&mut function.attrs, "needs").first().map(|a| a.parse_args::<syn::Ident>()).transpose()?;
    let is_joined = !take(&mut function.attrs, "joined").is_empty();
    let help = docs(&function.attrs);
    if help.is_empty() {
        return Err(syn::Error::new_spanned(&function.sig, "describe the event: the editor shows it"));
    }
    Ok(Row { method: function.sig.ident.clone(), kind, message, is_changed, permission, help, is_joined })
}

pub fn expand(mut item: ItemTrait) -> syn::Result<TokenStream> {
    let rows = item.items.iter_mut().map(row).collect::<syn::Result<Vec<_>>>()?;
    let kinds: Vec<_> = rows.iter().map(|r| &r.kind).collect();
    let messages: Vec<_> = rows.iter().map(|r| &r.message).collect();
    let helps: Vec<_> = rows.iter().map(|r| &r.help).collect();
    let texts: Vec<_> = rows.iter().map(|r| r.method.to_string()).collect();
    let changed: Vec<_> = rows.iter().map(|r| r.is_changed).collect();
    let needs = rows.iter().map(|r| match &r.permission {
        Some(permission) => quote!(Some(crate::permission::Permission::#permission)),
        None => quote!(None),
    });
    let (own, own_kinds): (Vec<_>, Vec<_>) =
        rows.iter().filter(|r| messages.iter().filter(|m| ***m == r.message).count() == 1).map(|r| (&r.message, &r.kind)).unzip();
    let mut alone: Vec<&Type> = Vec::new();
    for row in rows.iter().filter(|row| !row.is_joined) {
        if !alone.contains(&&row.message) {
            alone.push(&row.message);
        }
    }
    let stops = alone.iter().map(|message| {
        let is_changed = rows.iter().any(|row| row.is_changed && row.message == **message);
        is_changed.then(|| {
            quote! {
                fn is_stopped(&self) -> bool {
                    crate::events::Cancel::is_cancelled(self)
                }
            }
        })
    });
    let stopped = rows.iter().map(|r| {
        if r.is_changed {
            quote!(crate::events::Cancel::is_cancelled(message))
        } else {
            quote!({
                let _ = message;
                false
            })
        }
    });
    Ok(quote! {
        #item

        #[doc(hidden)]
        #[derive(Debug, Clone, PartialEq)]
        pub enum Event {
            #(#kinds(#messages)),*
        }

        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        pub enum EventKind {
            #(#[doc = #helps] #kinds),*
        }

        impl EventKind {
            pub const ALL: &'static [Self] = &[#(Self::#kinds),*];

            pub fn name(self) -> &'static str {
                match self { #(Self::#kinds => #texts),* }
            }

            pub fn description(self) -> &'static str {
                match self { #(Self::#kinds => #helps),* }
            }

            pub fn can_be_changed(self) -> bool {
                match self { #(Self::#kinds => #changed),* }
            }

            /// What the player has to allow before a plugin hears of it.
            pub fn permission(self) -> Option<crate::permission::Permission> {
                match self { #(Self::#kinds => #needs),* }
            }
        }

        impl Event {
            pub fn kind(&self) -> EventKind {
                match self { #(Self::#kinds(_) => EventKind::#kinds),* }
            }

            pub fn is_cancelled(&self) -> bool {
                match self { #(Self::#kinds(message) => #stopped),* }
            }

            #[doc(hidden)]
            pub fn messages(shapes: &mut impl crate::wire::Shapes) {
                #(shapes.shape::<<#messages as crate::events::Message>::Carried>(#texts);)*
            }

            pub(crate) fn pack(&self) -> crate::events::Packed {
                match self { #(Self::#kinds(message) => crate::events::Packed::new(EventKind::#kinds, message)),* }
            }

            pub(crate) fn unpack(packed: &crate::events::Packed) -> Option<Self> {
                match packed.kind() { #(EventKind::#kinds => packed.read().map(Self::#kinds)),* }
            }
        }

        #(impl crate::events::Message for #alone {
            type Carried = Self;

            #stops
        })*

        #(impl From<#own> for Event {
            fn from(message: #own) -> Self {
                Self::#own_kinds(message)
            }
        }

        impl TryFrom<Event> for #own {
            type Error = EventKind;

            fn try_from(event: Event) -> Result<Self, EventKind> {
                match event {
                    Event::#own_kinds(message) => Ok(message),
                    other => Err(other.kind()),
                }
            }
        })*
    })
}
