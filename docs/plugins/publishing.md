# Publishing

## A plugin of somebody else

Building a plugin runs code of who wrote it on your computer, as with any project in Rust. `cargo plugin dev`, `check` and
`pack` build it. Read the code first, and its dependencies. A `.plugin` file is another matter: the client keeps it inside of
its limits.

## A file to share

```
cargo plugin pack
```

It checks the plugin and writes `dist/night-light.plugin`. That single file has everything: the program, the images, the
texts, the views and the [pictures](#what-the-player-sees) of its page.

Whoever receives it drops it on the window of the client. The client says who made it and what it can do, warns that
nobody has reviewed it, and asks whether to install it. They need neither Developer mode nor to know any folder.

`cargo plugin check` only checks it. It tells you:

- which of its [tests](trying.md#tests) fail, and the mistakes the compiler finds
- how a line could be written better. That is a `note`, and you can leave it as it is
- what is missing in `Cargo.toml`: who made it, and the name and the description in English
- the [permissions](limits.md#permissions) it uses and does not declare, with the line of your code that needs each one, and those
  it declares and does not use
- the commands without a line with `///`, and the keys and commands you use twice
- what it will be able to do, as the player will read it

## What the player sees

The client has a shop of plugins. Before installing yours, a player reads who made it, what it does and what it can do. It
all comes from `Cargo.toml`. Only the name, the author, the description and the permissions it uses are needed. The rest makes
your page better:

```toml
[package.metadata.plugin]
category = "tools"
page = "https://example.com/pip/tea-timer"
details = { en = """
Write how many minutes your tea needs and go on playing.

It can:
- count several cups at once""" }

[package.metadata.plugin.permissions]
chat = { en = "To start when somebody says that there is tea" }

[package.metadata.plugin.news]
"1.1.0" = { en = "The bell is louder." }
```

| | What the player sees | Limit |
|---|---|---|
| `authors` | "by Pip" in every list, on its page and before installing. A name, never an email | 5, of 40 letters |
| `name` | its name, by language | 40 letters |
| `description` | the line under its name, by language | 160 letters |
| `permissions` | what it can do, in the words of the client, and [why](limits.md#say-why) in yours, by language. On its page and before installing | 120 letters each reason |
| `icon` | its picture | 40 by 40 pixels, and 16 KB |
| `category` | where it is in the list on the left of the shop: `chat`, `rooms`, `building`, `trading`, `people`, `looks`, `windows`, `sounds`, `games` or `tools` | one |
| `details` | what its page says under "Description", by language. An empty line begins a paragraph, and a line with `- ` is one of a list | 2000 letters |
| `news` | "New in version…", by language. Somebody who skipped versions reads the last three they missed | 500 letters each |
| `page` | a button to your page or your code. The player sees the address and accepts before it opens | `https` only |
| `pictures/` | the pictures of its page, in the order of their names, which have only letters, numbers, `-` and `_` | 4 PNG, of 1 MB and 1280 pixels a side |

[Writing the texts of the interface](../writing.md) helps with the description, the settings and the notices of your plugin.

`cargo plugin shot --to pictures/1-window.png` takes a picture of the window, and `cargo plugin shot --clean` one of the room and
the plugin [without the rest of the client](trying.md#a-picture). The day of each version is written when it is published.

You do not write how it is used: its page says it from your windows, keys, commands and menus, with the `///` line of each
method.

## In the list of the client

The client has a list of plugins that players install with a click. All of them are in one repository,
[rustbbo-plugins](https://github.com/michyaraque/rustbbo-plugins). To add yours:

1. Put its folder in `plugins/`, and change nothing outside of it.
2. Make sure that `cargo plugin check` says it is right.
3. Commit its `Cargo.lock`, the file where cargo writes which version of everything you used, so that it is built with the same
   ones.
4. Open a pull request: the page of GitHub where you offer your change and we talk about it.

A person reads the code. They look at seven things:

- It does what it says.
- It asks for what it needs and nothing else, and the reasons it gives are true.
- It is open about what it does by itself: what it repeats in the name of the player has the permission
  [`automation`](asking.md#in-the-name-of-the-player), with a reason that says what it repeats and how it is stopped.
- It does not get things for free.
- It is yours, and so are its pictures, or you may share them and say where they come from.
- It can be read: the code in English, with the names and the files, few dependencies, and no `build.rs`, which is a
  program that would run in our computer while yours is built. The texts of the player can be in any language, in `texts/`.
- It has no comments: the names, the types and the tests say what the code does. The line with `///` of a command, a key, a menu or a
  `#[tool]` is not one, because the player or the AI reads it.

Once it is accepted it is built from that code, never from a file you send. The list is signed, and the client only
installs what matches it.

## Updates

Change the code, raise `version` and open another pull request. The client offers the
new version when the player opens the window of plugins, or once a day if they turned that on.

If you share a file instead, the player drops the new one on the client. It asks before changing anything, and says which
version they have, which one comes and what is new in it.

What the player had saved stays. [Settings](settings.md#when-you-change-them) says what happens when you change the
fields. If the new version declares more permissions, or more pages, the player has to accept them before it runs again.
Changing a reason asks nothing.

Do not change the `name` of `[package]`: for the client it would be another plugin.

## Will my plugin go on working?

Yes, while the client only gains new things. A plugin you built works in the next clients without touching it.

Now and then something that was there has to change. Then:

- The plugins of the repository are built again. If yours no longer compiles, its code has to be changed first.
- If you share the file yourself, build it again: run `cargo update -p plugins` in its folder and then
  `cargo plugin pack`. Until then the client does not start it, and says that it was made for another version.

It can also be the other way round. A plugin that was built with a newer client may not start in an older one: the
player has to update the client.
