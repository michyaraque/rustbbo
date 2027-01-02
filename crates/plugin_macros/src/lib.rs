#![forbid(unsafe_code)]

mod actions;
mod calls;
mod cancellable;
mod choice;
mod event_table;
mod events;
mod files;
mod given;
mod image;
mod names;
mod plugin;
mod spelling;
mod tool;
mod view;

use proc_macro::TokenStream;
use syn::{DeriveInput, ItemImpl, ItemStruct, ItemTrait, LitStr, parse_macro_input};

fn finish(result: syn::Result<proc_macro2::TokenStream>) -> TokenStream {
    result.unwrap_or_else(syn::Error::into_compile_error).into()
}

/// Makes a struct a plugin: its fields are its settings, saved on their own.
///
/// `#[default(value)]` gives a field its first value, `#[skip]` keeps it out of the saved settings, `#[was("old_name")]`
/// keeps what it had when it was called so, and `#[part]` says that
/// it is a part of the plugin with its own events and actions.
#[proc_macro_attribute]
pub fn plugin(options: TokenStream, item: TokenStream) -> TokenStream {
    finish(plugin::expand(options.into(), parse_macro_input!(item as ItemStruct)))
}

/// Makes a struct a part of a plugin, with its own settings, `#[events]` and `#[actions]`.
///
/// A big plugin is written as some small files, one for each part: `#[part] doors: Doors` in the struct of the plugin.
#[proc_macro_attribute]
pub fn part(options: TokenStream, item: TokenStream) -> TokenStream {
    finish(plugin::expand_part(options.into(), parse_macro_input!(item as ItemStruct)))
}

/// Makes a struct something that a setting can hold, alone or in a list: `#[saved] struct Outfit { name: String, look: Look }`.
///
/// It can be copied, compared and saved. As in a plugin, `#[default(value)]` gives a field its first value, `#[was("old_name")]`
/// keeps what it had with another name and `#[skip]` keeps it
/// out of what is saved. A field you add later has its first value in what was already saved, and nothing else is lost.
#[proc_macro_attribute]
pub fn saved(options: TokenStream, item: TokenStream) -> TokenStream {
    finish(plugin::expand_saved(options.into(), parse_macro_input!(item as ItemStruct)))
}

/// Marks the `impl Events for …` of a plugin, so that the client only wakes it for the events written there.
///
/// `#[packets(Incoming::Chat)]` over `packet_in` or `packet_out` says which messages it wants.
#[proc_macro_attribute]
pub fn events(_: TokenStream, item: TokenStream) -> TokenStream {
    finish(events::expand(parse_macro_input!(item as ItemImpl)))
}

/// Marks the `impl` whose methods appear in the client: `#[key]`, `#[command]`, `#[menu]`, `#[toolbar]`, `#[every]`,
/// `#[window]`, `#[tab]`, `#[settings]`, `#[panel]` and `#[overlay]`.
///
/// `#[tool]` lets the AI the player has chosen run a method, in a talk of `Ai.ask(…)`. With `#[tool(shared)]` the method is also offered to other plugins.
///
/// `#[confirm("Sure?")]` over a method asks the player first, and `#[ask("Who?")]` asks them to write what it receives when
/// nothing was given.
#[proc_macro_attribute]
pub fn actions(_: TokenStream, item: TokenStream) -> TokenStream {
    finish(actions::expand(parse_macro_input!(item as ItemImpl)))
}

/// What only means something inside `#[actions]`: written in another place, it says where it goes.
macro_rules! places {
    ($($name:ident)*) => {
        $(#[doc(hidden)]
        #[proc_macro_attribute]
        pub fn $name(_: TokenStream, item: TokenStream) -> TokenStream {
            let help = concat!("`#[", stringify!($name), "]` goes over a method of an `impl` that has `#[actions]` over it");
            let mut told: TokenStream = syn::Error::new(proc_macro2::Span::call_site(), help).into_compile_error().into();
            told.extend(item);
            told
        })*
    };
}

places!(tool key command menu toolbar every window tab settings panel overlay confirm ask);

/// An image of the `images` folder of the plugin, by its file name. It does not compile when the file is missing.
#[proc_macro]
pub fn image(name: TokenStream) -> TokenStream {
    finish(image::expand(&parse_macro_input!(name as LitStr)))
}

/// Makes an enum of the plugin something to pick with `ui.choice` or `ui.radio`, which can also be a setting.
///
/// Each value is shown with its name in words, or with the text of `#[label("…")]`.
#[proc_macro_derive(Choice, attributes(label))]
pub fn choice(item: TokenStream) -> TokenStream {
    finish(choice::expand(parse_macro_input!(item as DeriveInput)))
}

/// Makes a struct of the plugin something that a method with `#[tool]` can receive, alone or in a list. The `///` line of each field
/// is what the AI reads about it.
#[proc_macro_derive(ToolInput)]
pub fn tool_input(item: TokenStream) -> TokenStream {
    finish(tool::expand_input(&parse_macro_input!(item as DeriveInput)))
}

/// Ties an empty struct to a view of the `views` folder: it gets a field for each `id` of its HTML, to use with `ui.view`.
#[proc_macro_attribute]
pub fn view(file: TokenStream, item: TokenStream) -> TokenStream {
    finish(view::expand(&parse_macro_input!(file as LitStr), parse_macro_input!(item as ItemStruct)))
}

#[doc(hidden)]
#[proc_macro_attribute]
pub fn calls(handle: TokenStream, item: TokenStream) -> TokenStream {
    finish(calls::expand(&parse_macro_input!(handle as syn::Ident), parse_macro_input!(item as ItemTrait)))
}

#[doc(hidden)]
#[proc_macro_attribute]
pub fn event_table(_: TokenStream, item: TokenStream) -> TokenStream {
    finish(event_table::expand(parse_macro_input!(item as ItemTrait)))
}

#[doc(hidden)]
#[proc_macro_attribute]
pub fn cancellable(_: TokenStream, item: TokenStream) -> TokenStream {
    finish(cancellable::expand(parse_macro_input!(item as ItemStruct)))
}
