# How it is built inside

This page is for those who work on the client. You do not need it to write a plugin.

| Crate | What it has |
|---|---|
| `crates/plugins` | what an author uses: events, calls, places and controls |
| `crates/plugin_macros` | `#[plugin]`, `#[events]`, `#[actions]`, `image!` and the ones that write the tables |
| `crates/plugin_host` | reads packages and runs them with a limit of memory and work |
| `crates/cargo_plugin` | the command `cargo plugin` |
| `crates/plugins/src/testing` | the pretend client of the tests of a plugin |
| `crates/assistant` | the conversation with the AI, its tools and the format of each service |
| `crates/client/src/modules/client_plugins` | the side of the client: loads them, tells them what happens and shows their windows |

## Calls

`crates/plugins/src/api/<area>.rs` has one trait for each area. The trait is the table: the author gets `Me.walk((4, 7))`
with its description from it, and the client implements the same trait in `client_plugins/desk/<area>.rs`. A call that
is not answered does not compile.

A call that returns nothing is an order. One that returns something is a question.

To add a call, write its line at the end of the trait and its answer in the desk. A new area goes at the end of `areas!`.
The order matters: see [When the API changes](#when-the-api-changes).

A call with `#[doc(hidden)]` only travels: the author does not see it, and another method is what they use. `furni.move_to(…)` has
one for the floor and one for the walls, because the format of the first one was already published.

## The AI

The plugin never talks with it. `Ai.ask` gives the client a `Talk` with the specifications of its tools
(`crates/plugins/src/tools.rs`), and the client sends it back `Input::Tool` for each one the AI uses, which goes through the same
`Desk` as any other call. `Rhythm::Asked` leaves out what others notice, and `Rhythm::Automated` does not. A tool that answers `Told::Later` is sent again every 50 ms
with the same, and `Input::StopTool` tells it when nobody waits any more.

`FurniTools` is in `crates/plugins/src/tools/build`: `orders.rs` reads the lines, `work.rs` has what each one needs to become true in the
room and goes on when it is, and `pad.rs` chooses the stacking tile.

`crates/assistant` has the conversation and the format of each service, without network except in `send.rs` and `native.rs`. The
history only grows at its end during a question, and what the AI said goes back as it came. The next question begins with what was said
and without the tools. `session.rs` keeps Claude Code open meanwhile. The one that the player has chosen is in
`crates/client/src/assistant`, and each plugin has its talks in `client_plugins/kept/talks.rs`.

A tool can need more work than what fits in a picture of the screen. `Machine::begin` runs the plugin until its time is over and leaves it half done,
and `Machine::go_on` goes on in the next one (`crates/plugin_host/src/machine/turns.rs`). A plugin does one thing at a time: if something else is
asked meanwhile, the tool is finished first, with the permissions it began with (`client_plugins/running/tooling.rs`).

## Permissions

`#[needs(Walk)]` over a call ties it to a permission. Every permission is a function the program imports, so what a plugin
uses is read from its program and cannot be hidden. An event with `#[needs(…)]` counts too, because the program says
which ones it hears.

What a timer repeats is known when it runs: `crates/plugins/src/rhythm.rs` says which timers go on by themselves and which
orders they need `automation` for, in the client and in the tests. A program built before that permission existed is left as
it was.

What its author declares travels in `plugin.json` and in the list of the shop, with the reasons and the hosts
(`plugin_host::Reason`). `Machine::agrees_with` compares both, and `client_plugins/opened.rs` is the only door: every plugin
goes through it, from the shop, from a file or from the folder. What is granted comes from the program and from what the player
accepted, never from what is declared.

`crates/plugins/src/needs.rs` says which methods need each permission, for `cargo plugin` to find the line of a plugin that
asks for one. It is written with the reference.

## Events

The trait `Events` in `crates/plugins/src/events/mod.rs` is the list. The client fills them in from three places that
every module goes through, which are in `client_plugins/gates.rs`:

- `admits_event`: clicks, keys and everything of the interface
- `admits_message`: what is sent to the hotel
- `admits_packet`: what arrives

The translations of the last two are tables in `client_plugins/translate/<area>.rs`. When no plugin is running, none of
the three is called, and a frame only looks for news of the folder and of the shop. An event travels closed, so a plugin only has the code to open the ones it hears.

The steps of a crowd travel together (`#[joined]` in the table, `events/steps.rs`): up to fifty in one message, and each
user is only told whole when something of them has changed. The author still writes `user_moved` for one step.

## Choices

`choices!` writes an enum with its descriptions. Each one is tied to the table of the client by a `match` without a
default arm or by a test, so it cannot fall behind. `catalogue::ENUMS` lists them.

## Windows

Nothing that others notice, or the player hears, is done while something is only being drawn: `src/drawing.rs` leaves the order out
and says where it is. An order of the table that can be repeated without harm, or that only asks, has `#[while_drawing]`.

A panel inside of a window of the client is a small window of its own over a room that the other makes for it: the infostand adds
an empty part to its list (`game_infostand/added.rs`), and any other window with a frame is painted longer than it is
(`lengthened`), without knowing it. `ui::guests` says how much each one has to grow, and keeps the panel right over it.

A view runs when something may have changed and returns a list of controls. The window is only built again when that list
is different. Overlays are the same, and the client places their marks in every frame. They also run in the frame where what is under the
pointer, what goes with it, the held keys, the zoom or the heights of the room change (`sight.rs`), unless the plugin already takes long.

## In the client

| In `client_plugins/` | What it does |
|---|---|
| `roster.rs` | which plugins run: how one begins, and what changes for the client when it comes or goes |
| `opened.rs` | a plugin whose program is read and checked, away from the frame |
| `kept/loans.rs` | what it put in the place of a choice of the player, to give it back |
| `gates.rs`, `telling.rs` | what goes through, and how it is told |
| `acting.rs`, `desk/` | what makes a plugin run, and the answers to its calls |
| `running/`, `kept/` | one plugin that runs, and what belongs to it |
| `records/` | what the hotel has said about the things plugins ask for |
| `window/`, `interface.rs`, `fixtures.rs`, `friend_bar.rs` | its views, its windows and the places it has in the client |
| `scenery/`, `theme.rs`, `changes.rs` | how it changes the room, the windows and the chat while it runs |
| `manager/`, `orders.rs` | the window where the player finds, installs and removes plugins, and what they order there |
| `workbench/`, `catalogue/` | what only those who write plugins see |

What the client and `cargo plugin` have to agree on is written once: the names of the files of a package, the list of the
shop and the mistakes of a build are in `crates/plugin_host`, and the limits a test has to know too are in
`crates/plugins/src/limits.rs` and `files.rs`.

## Limits

A plugin has 32 MB. Each message is a job (`running/work.rs`) that runs in slices of a million steps, about 1 ms, and can
be left half done. `budget.rs` has the time all the plugins share in a frame: a quarter of it, between 1 and 4 ms.
What does not fit waits in the queue of its plugin, in order, and `carrying_on.rs` goes on with it in the next frame,
beginning each time with another plugin, and uses what it answers.

An event the plugin can change or stop needs its answer at once. It has 30 ms, and then the client goes on as if the
plugin had said nothing. While a plugin has something half done, its menus and icons are as it last said.

A job that takes 2400 million steps does not end: the plugin is stopped alone, the reason goes to the log and it is
started again once in each session. Steps are counted, and not time, so a pause of the computer stops nobody. Time is
only used to slow down: `running/effort.rs` draws the windows of a heavy plugin each 0.5, 1 and 2 seconds instead of each
0.25, and gives it less time for what cannot wait.

## Loading it again

A version that its author has just built takes the place of the one that is running, with its settings and its windows.
It is started and its open windows are drawn first. If that breaks, the old one goes on. This is in
`client_plugins/renewal.rs`, and what the author sees while trying it is in `client_plugins/workbench/`.

## What is saved

What the player accepted, the keys they changed and whether its icon is in the bottom bar are in `plugins.json`, beside the folder
of the plugins. In a browser the files go through `platform::folder`
to the private storage of the page, or to the folder the player picked in the Chrome extension, and what was accepted always stays in
the browser. The demo hotel reads it and never writes it.

Settings and `Storage.save` are JSON written by `crates/plugins/src/settings/`, and not by `serde_json`, which refuses a map
whose keys are not texts and forgets `Some(None)` and the numbers that are not one. Whatever is not a text, a number or a
choice is written as a key with its own JSON. `tests/saving.rs` checks that each kind of setting is read as it was written, in a
field, as a key and inside of others: add there any new one.

## When the API changes

People have plugins that are already built, and they have to go on working. Two numbers in `crates/plugins/src/lib.rs`
travel inside every program:

| | Raise it when | What an older plugin does | What a newer plugin does |
|---|---|---|---|
| `ADDITIONS` | the API gains something | works | does not start: the client has to be updated |
| `API` | something that was there changes. Put `ADDITIONS` back at 0 | does not start: it has to be built again | the same |

You do not have to work out which one. `cargo test -p plugins --test format` compares everything that travels between a
plugin and the client with what the last published client had, and says which number to raise.

What counts as gaining something:

- a new call, event, permission or message, at the end of its list
- a new choice in an enum that a plugin only sends, or that only arrives inside an event

What counts as changing something:

- moving, renaming or removing anything
- another permission for a call or an event that was there: the plugins that use it do not declare it
- another field in what a call answers or an event brings
- a new choice in an enum that a call answers, because an older plugin could not read it

The format of the last client is in `crates/plugins/tests/format/published.txt`. It is written when a client is about to
be published, and the test asks for it:

```
UPDATE_FORMAT=1 cargo test -p plugins --test format
```

## This documentation

The pages in `reference/` are written from the code:

```
cargo test -p plugins --test reference -- --ignored
```

The one of [the demo hotel](reference/demo-hotel.md) is written by the client:

```
cargo test -p client --lib write_the_page_of_the_demo_hotel -- --ignored
```

A test fails when they are out of date. Another one fails when something an author can see has no `///` line.

`cargo test -p plugins --test guide` compiles every Rust example of the guide, runs the tests inside of them, and
checks every link. An error names the page and the line of the document.

How an example begins says what is put around it: see `Shape` in `crates/plugins/tests/guide/examples.rs`. Another block
with a path behind its language, such as `json texts/es.json`, is written to that file for the examples that use it.
