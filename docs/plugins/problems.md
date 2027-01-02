# When something fails

## It does not compile

The error is on the line of your code that has to change, and says what to write. With `cargo plugin dev` you read it in
the terminal and in the client, in a box called "To fix". These need a few more words:

| It says | Because |
|---|---|
| there is no event `wlak`: did you mean `walk`? | what is inside `#[events]` has to be one of [these](reference/events.md) |
| there is no images/icno.png in this plugin, did you mean "icon.png"? | the pictures are looked for in `images/` while it is built |
| this place has no condition: use an `if` inside the method | a window, `#[settings]` and `#[every]` are [always there](places.md#only-sometimes) |
| the events of `…` never run: `#[events]` is missing | without it the client does not know that the plugin listens |
| conflicting implementations of trait `OnlyOneActionsForEachStruct` | a struct has one `#[actions]`, and one `#[events]`. In another file write a plain `impl` with the methods they call, or make it a [part](parts.md) with its own |
| `#[key]` gives nothing to the method | a key cannot say a number or a name: receive an `Option<…>`, or ask for it with [`#[ask("…")]`](places.md#asking-the-player-first) |
| a `String` takes the rest of the line | put it [last](places.md#a-command) |
| the method of an action cannot receive a … | a key, a command or a menu can only give [these](places.md#a-command) |
| … cannot be saved with the settings of the plugin | write `#[skip]` over it, or give your type [`Choice` or `#[saved]`](settings.md#settings) |
| the plugin does not know the first value of a … | write `#[default(…)]` over the field |
| type annotations needed, in a timer such as `\|plugin\| …` | your program has a plugin and [parts](parts.md), and the timer does not know whose it is. Write `\|plugin: &mut Self\| …`, or give it a method: `Self::ring` |
| expected `bool`, found `Response<…>` | a button has to be asked what happened: `if ui.button("Go").clicked() {`. So does a switch, with `.changed()` |
| `chat` is an event: move it to `#[events]` | what happens goes in `#[events] impl Events for …`, and `#[actions]` is for the places |
| borrowed data escapes outside of method, in a timer | it uses `self`, and the timer runs later, when this `self` is gone. Use [what it is given](asking.md#timers) |
| cannot borrow `self.things` as mutable because it is also borrowed as immutable | you remove from a list while it is being drawn. Keep which one it was and [remove it afterwards](windows.md#lists) |
| the trait bound `Mood: Ord` is not satisfied | an enum of yours is the key of a table. Add `Eq, PartialOrd, Ord` to its [`derive`](settings.md#tables) |
| … `serde` … | you do not need it: write [`#[saved]`](settings.md#settings) over your struct |
| can't find crate for `std` | the target is missing: `rustup target add wasm32-unknown-unknown` |

## `cargo plugin check` complains

What begins with `-` has to be fixed. What begins with `note` may be on purpose. `cargo plugin dev` says the same when you
save a file.

| It says | Because |
|---|---|
| this file is not good JSON | JSON is the way the texts are written: `"English": "Translation"`, with commas between them. A comma or a quote is missing in the line it says, or one before it. Until then nothing of that file is used |
| the plugin has no text "Stand stil": did you mean "Stand still"? | what is on the left in `texts/` has to be the text of the code, letter by letter |
| write {} for what changes in the text | in the code it can be `"{count} people"`, but in `texts/` it is always `"{} people"` |
| `warning: unused …`, or another of the compiler | it works, but something is surely not as you meant it. Take away what is not used |
| note: … (replace with: `…`) | the same line, written in a shorter or clearer way. It is only an advice |
| no hotel has this language | the name of the file is one of [these](assets.md#languages) |
| these have no translation and stay in English | only a reminder: the player sees them as you wrote them. `cargo plugin check --texts` lists all of them |
| it only has the texts a new plugin comes with | `texts/es.json` is still the one of the example. Translate yours in it, or delete it |
| nothing opens the window … | it has no other place over it and no line of the code opens it. See [below](#my-window-does-not-open) |
| it cannot ask for …: add "api.example.com" to the hosts of web in Cargo.toml | a plugin only asks the [hosts it says](web.md#reading-a-page) |
| web has to tell the player, in your words, why it needs the internet and what it does there | the player reads both before installing: write them in the [section of web](web.md#reading-a-page), in place of … |
| it sends DELETE requests: write methods = […] in the web of Cargo.toml | a plugin only uses the [methods it lists](web.md#a-whole-request); without `methods`, `GET` and `POST` |
| it writes the header Authorization: add "Authorization" to the headers of web in Cargo.toml | a request only writes the [headers its web lists](web.md#a-whole-request), besides `Accept`, `User-Agent` and the other three that go always |
| it uses walk, and does not say so: … write: … | copy the line it says in your `Cargo.toml`. The lines after it tell which part of your code needs each [permission](limits.md#permissions) |
| no line of src was found that asks for … | something you use does it inside, such as another crate. The [reference](reference/permissions.md) says what needs it |
| nothing in the plugin uses walk: take it out | you ask the player for more than you need. If it is for later, write it when you use it |
| there is no permission "wlak". Did you mean walk? | the names are [these](reference/permissions.md), in lower case |
| the reason of a permission cannot lead anywhere | a [reason](limits.md#say-why) has no pages nor emails. Two words with a dot between them and no space look like one |

## It does not appear

- **It does more than it says.** The page of the plugin says so. Its `Cargo.toml` lacks a
  [permission](limits.md#permissions): `cargo plugin check` tells which one. With `cargo plugin dev` it runs all the same.
- **It waits for you.** A plugin that asks for permissions stays off until you accept them, in the window of the plugins
  (`:plugins`). With `cargo plugin dev` it does not ask.
- **It is not in the folder.** The client looks in the folder `plugins` beside its program, wherever you open it from. On a
  Mac it is `Library/Application Support/Rustbbo/plugins` in your own folder. It takes `.plugin` files, and folders with a
  `plugin.json` and a `plugin.wasm`. With Developer mode on, the options of the window have a button to open it. The easiest
  is to drop the `.plugin` file on the window of the client.
- **Its key does nothing.** While something is written in the chat, only keys that do not write reach a plugin. The page
  of the plugin also says when another one uses the same key.

## My window does not open

- **Nothing opens it.** `#[window]` only says how it is. Add `#[command("…")]` or `#[toolbar(…)]` over the same method, or write
  `Self::PANEL.open()` where it has to open.
- **It opened and closed.** The command and the icon open the window, and close it when it is open.
- **It is another method.** `PANEL` is the name of the method in capitals: for `fn notes` it is `Self::NOTES`.
- **The plugin does not run.** Look at [what comes before](#it-does-not-appear).

With Developer mode on, the page of the plugin, in `:plugins`, has a button to open each of its windows. If it opens there, the
plugin is right and the way to open it is not. Players only see there the windows that have another place, such as a command.

## It stopped

The page of the plugin says that it is paused. With Developer mode, the client also shows the file and the line of your
code where it broke. The usual reasons:

- `[0]` or `[index]` on an empty list. Use `.first()` or `.get(index)`.
- `.unwrap()` on something that is not always there, such as `Me.tile()` out of a room. Use `if let Some(tile) = …`.
- "`clock` took too long": in that method there is a loop that does not end, or [too much work](limits.md#limits).

## It answers late

A click takes a while, or its window does not change: one of its methods takes long, and the rest waits for it. Keep what
does not change instead of calculating it in each drawing, and do long work a bit at a time with
[a timer](asking.md#timers). The log says "it takes too much time" when its windows are drawn less often.

## It runs, but does nothing

Open the [developer window](trying.md#the-developer-window) with `:dev`. If the event is not in "What happens", it did
not arrive. If it is, look at the calls below it and at what they answered.

- **Its command answers how it is written.** `:timer` alone answers "Write :timer <minutes>" when the method asks for a
  number, and `:timer ten` says what is wrong with it. The player reads it in their language, and `minutes` is the name of
  the argument in your code: choose one they understand, and translate it in `texts/` like any other text.
- **It is in the middle of a window.** An order such as `Chat.say` or `Sound::Credits.play()` outside of a `clicked()` is left
  out, and the terminal says its line. A window is [drawn again and again](windows.md#it-runs-many-times).
- **A field starts empty.** `line.contains("")` is always true and a brightness of 0 is black. Use
  [`#[default(…)]`](settings.md#settings).
- **You are not in a room.** The calls about the room answer nothing, or `None`.
- **You painted it and painted it again.** [The last one wins](room.md#changing-how-you-see-it).
- **The room was not ready.** `room_entered` is the moment to look at a room. Before it, it may have no name.
- **You need something you do not have.** Rights to move a furni, the club for some gestures and dances, a bubble of
  your own to speak with it. The client leaves out what the player could not do by hand.
