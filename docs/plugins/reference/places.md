# Places and attributes

This page is written from the code. Do not change it by hand.

What is written over a struct, a field or a method.

## Where a method appears

Inside `#[actions] impl …`. A method can have several.

| Place | What it does |
|---|---|
| `#[key(Key::F6)]` or `#[key(Modifier::Ctrl, Key::B)]` | that key runs the method. The player can choose another key. |
| `#[command("clone")]` | writing `:clone` in the chat runs the method. The words behind it are what the method receives. |
| `#[menu(Menu::User, "Copy the look")]` | an entry of the menu of a user, a bot, a pet, a furni or a friend, which the method receives. `icon = "look.png"` gives it an image of `images/`, and in the friend bar it is then one more button of the card. |
| `#[toolbar("icon.png", "Butler")]` | an icon of `images/` in the bottom bar, with a text when the pointer is over it. `count = self.unread` writes a number on the icon, and `active = self.is_on` lights it while something is on. |
| `#[every(Duration::from_secs(1))]` | the method runs when the plugin starts and then again each time that much passes. |
| `#[window("Butler", width = 320)]` | a window that the method draws. `height = 200` gives it a fixed height and `resizable = true` lets the player change its size. |
| `#[tab(Page::Settings, "Butler")]` | a page in the settings of the client that the method draws. Only that window takes pages. |
| `#[settings]` | what the method draws is the settings of the plugin, in the window of the plugins. |
| `#[panel(Panel::User, "Notes")]` | a part of the information of who or what is selected, or of the column on the right, that the method draws. `#[panel(Page::Friends, "Notes")]` is one at the end of a window of the client. |
| `#[overlay]` | the method draws over the room. |

## What a method can receive

After `&mut self`, or after the `ui` when it draws.

| Type | What it is |
|---|---|
| `User` | The one of the menu, the one with the name that was written, or the selected one when nothing was written. |
| `Friend` | The one of the menu, or the one with the name that was written. |
| `Bot` | The one of the menu, or the one with the name that was written. |
| `Pet` | The one of the menu, or the one with the name that was written. |
| `Furni` | The one of the menu, the one with the name, the code or the number that was written, or the selected one when nothing was written. |
| `FurniClass` | The one with the name or the code that was written, whether there is one in the room or not. |
| `Color` | Its name in English, such as `red`, or its code, such as `#ff8000`. |
| `Tile` | Two numbers. |
| `String` | The rest of the line, or the name of the one of the menu. |
| `Option<T>` | The same as without `Option`, but nothing when nothing was written. |
| `i32` | A number. |
| `u8` | A number. |
| `u32` | A number. |
| `u64` | A number. |
| `usize` | A number. |
| `f32` | A number, with decimals or without them. |

## The rest

| Name | What it does |
|---|---|
| `#[plugin]` | Makes a struct a plugin: its fields are its settings, saved on their own. `#[default(value)]` gives a field its first value, `#[skip]` keeps it out of the saved settings, `#[was("old_name")]` keeps what it had when it was called so, and `#[part]` says that it is a part of the plugin with its own events and actions. |
| `#[part]` | Makes a struct a part of a plugin, with its own settings, `#[events]` and `#[actions]`. A big plugin is written as some small files, one for each part: `#[part] doors: Doors` in the struct of the plugin. |
| `#[saved]` | Makes a struct something that a setting can hold, alone or in a list: `#[saved] struct Outfit { name: String, look: Look }`. It can be copied, compared and saved. As in a plugin, `#[default(value)]` gives a field its first value, `#[was("old_name")]` keeps what it had with another name and `#[skip]` keeps it out of what is saved. A field you add later has its first value in what was already saved, and nothing else is lost. |
| `#[events]` | Marks the `impl Events for …` of a plugin, so that the client only wakes it for the events written there. `#[packets(Incoming::Chat)]` over `packet_in` or `packet_out` says which messages it wants. |
| `#[actions]` | Marks the `impl` whose methods appear in the client: `#[key]`, `#[command]`, `#[menu]`, `#[toolbar]`, `#[every]`, `#[window]`, `#[tab]`, `#[settings]`, `#[panel]` and `#[overlay]`. `#[tool]` lets the AI the player has chosen run a method, in a talk of `Ai.ask(…)`. With `#[tool(shared)]` the method is also offered to other plugins. `#[confirm("Sure?")]` over a method asks the player first, and `#[ask("Who?")]` asks them to write what it receives when nothing was given. |
| `image!` | An image of the `images` folder of the plugin, by its file name. It does not compile when the file is missing. |
| `#[derive(Choice)]` | Makes an enum of the plugin something to pick with `ui.choice` or `ui.radio`, which can also be a setting. Each value is shown with its name in words, or with the text of `#[label("…")]`. |
| `#[derive(Choice)]` | Makes a struct of the plugin something that a method with `#[tool]` can receive, alone or in a list. The `///` line of each field is what the AI reads about it. |
| `#[view]` | Ties an empty struct to a view of the `views` folder: it gets a field for each `id` of its HTML, to use with `ui.view`. |

## What a plugin and each of its parts can do with their settings

`self.settings()` is about the whole plugin, and `self.look.settings()` only about the part `look`.

| Method | What it does |
|---|---|
| `settings() -> String` | Every setting as a text: `Clipboard.write(&self.settings());`. To share only some, ask the part that has them: `self.look.settings()`. |
| `use_settings(text: &str) -> bool` | Puts the settings of a text that `settings` wrote. It says whether they were settings of this plugin, or of this part; when they are not, nothing changes. |
| `forget_settings()` | Gives every setting its first value. |
