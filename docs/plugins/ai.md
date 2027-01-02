# An AI in your plugin

The client has no assistant. It gives you a connection with the AI the player has chosen, and your plugin does the rest: who the AI is, how it
is talked to, what it can do and how its answer is shown. It can be a helper that builds, a character that speaks, a referee or something that
nobody sees.

The player connects the services they have, of a company or of their own computer, and your plugin uses them. You need neither
`web` nor a place for a key, and you never see one.

## Ask something

```rust
use plugins::prelude::*;

#[plugin]
struct Clerk;

#[actions]
impl Clerk {
    /// How many furni of the room have this name.
    #[tool]
    fn count(&mut self, name: String) -> usize {
        Furniture.named(&name).len()
    }

    /// Asks the clerk about the furni.
    #[command("clerk")]
    fn ask(&mut self, words: String) {
        Ai.ask(&Talk::new("You keep the books of a room of furni. Answer in one sentence.").say(words));
    }
}

#[events]
impl Events for Clerk {
    fn ai_reply(&mut self, reply: &AiReply) {
        Chat.notice(reply.failure.as_ref().unwrap_or(&reply.text));
    }
}
```

`:clerk Are there more chairs than lamps?` and a moment later the answer is in the chat. The AI decides to use `count`, twice.

- `Talk::new(…)` says who the AI is and what it has to do. Say also what it must not do, and how long you want the answers.
- `#[tool]` lets it use a method. That is all it can do: it sees nothing of the client, and does nothing in it, that you have not given it.
- `.say(…)` is what you tell it now. The next time it remembers what was said before.
- `ai_reply` comes when it has finished. If it could not, `reply.failure` says why in the language of the player, such as
  that they have not chosen a model yet.

It can take from a second to some minutes. `Ai.is_thinking("")` says whether it is still at it, and
`Ai.stop("")` stops it.

## Your own tools

A tool is a method with `#[tool]` in an `impl` with `#[actions]`:

```rust
#[plugin]
struct Keeper {
    favourites: Vec<String>,
}

#[actions]
impl Keeper {
    /// The names of the furni the player likes the most.
    #[tool]
    fn favourites(&mut self) -> Vec<String> {
        self.favourites.clone()
    }

    /// Remembers that the player likes a kind of furni.
    #[tool]
    fn remember(&mut self, furni: FurniClass) -> Result<(), String> {
        if self.favourites.contains(&furni.name) {
            return Err(format!("{} is already there", furni.name));
        }
        self.favourites.push(furni.name);
        Ok(())
    }
}
```

They are in all the talks of the plugin, and so are those of its [parts](parts.md).

- **The line with `///` is what the AI reads.** Say what the method does, when to use it and what its numbers mean. Without it, it
  does not compile.
- **It receives** numbers, `bool`, `String`, a `User`, `Bot`, `Pet`, `Friend`, `Furni`, `FurniClass`, `Tile` or `Color`, an enum with
  `#[derive(Choice)]`, and a `Vec` or an `Option` of any of them. When the AI gives something that is not that, it is told what was
  wrong and your method does not run.
- **It gives back** anything that can be [saved](settings.md). With a `Result`, the AI reads the error and tries another way, so
  write it for somebody who can mend it: "the tile 4,7 has a sofa" and not "wrong tile".
- A method can be a tool and have other places too, such as a `#[command]`.

When an argument has several parts, write a struct. The line over each field tells the AI what it is:

```rust
#[derive(ToolInput)]
struct Step {
    /// Which one moves
    furni: Furni,
    /// The tile where it goes
    to: Tile,
}
```

and receive `steps: Vec<Step>`. One tool that does many things at once is faster and costs the player less than one for each.

### A tool that takes its time

When the answer needs something that has not arrived yet, give back a `Poll`. With `Poll::Pending` the method runs again in a moment with
the same arguments, and the AI waits:

```rust
use std::task::Poll;

#[plugin]
struct Walker;

#[actions]
impl Walker {
    /// Walks to a tile and says when it has arrived.
    #[tool]
    fn walk(&mut self, tile: Tile) -> Poll<&'static str> {
        if Me.tile() == Some(tile) {
            return Poll::Ready("there");
        }
        Me.walk(tile);
        Poll::Pending
    }
}
```

### Few words

The AI reads what a tool answers, and the player pays for it. `4,7 chair` says the same as `{"tile": {"x": 4, "y": 7}, "name": "chair"}`
and costs much less. Give back a short `String`, and only what was asked for. When nothing is found, or something goes wrong, say what there
is and how to go on: a small model that only reads "0" believes it, and another one asks again and again. An answer longer than 12,000 letters is cut.

## Doing things in the name of the player

With `ask`, the tools can look at everything your plugin can. What others notice, such as moving a furni or speaking, is left out,
and the AI is told so. To let it act, use `automate`:

```rust
#[plugin]
struct Mover;

#[actions]
impl Mover {
    /// Moves a furni of the room to a tile.
    #[tool]
    fn move_furni(&mut self, furni: Furni, tile: Tile) {
        furni.move_to(tile);
    }

    /// Puts the room in order as you say.
    #[command("tidy")]
    fn tidy(&mut self, words: String) {
        Ai.automate(&Talk::new("You put rooms in order. Keep the door free.").with(RoomTools).say(words));
    }

    /// Stops what the AI is doing.
    #[command("enough")]
    fn enough(&mut self) {
        Ai.stop("");
    }
}
```

It needs the permission `automation`, as [a timer that acts](asking.md#in-the-name-of-the-player), besides the one of what it does,
here `furni`. Always give a way to stop it.

How much it does alone is your choice. You can let it work in front of the player, or have a tool that only draws
[ghosts](room.md) and a button that builds them. What cannot be undone is better shown first.

## Other plugins

A talk with `PluginTools` can use the other plugins the player has installed. The permission `plugins` is declared by the plugin whose talk uses them; the other plugins do not declare anything special. `Ai.ask` can search and read them; `Ai.automate` can also run commands and menu entries and touch their windows and panels. They run in their own plugin with their permissions, as `Rhythm::Once`, and do not count as made by the player: what still needs a click, such as buying or saving the floor, still needs it.

- `search`: finds what installed plugins can do, from their commands, menus, windows and panels, with help and parameters, and the plugins of the shop that are not installed.
- `run`: runs a command or a menu entry of another installed plugin with its parameters.
- `read`: gives one of its windows or panels as text, with a number for each control, including what is written in a canvas.
- `touch`: presses, writes or chooses in one of those controls, and gives the window or panel again.

A plugin can use one that uses a third; the chain cannot go back to a plugin that is already in it. If what the other plugin shows or notifies arrives later, as a price does, the tool waits with `Told::Later`. `Plugins.search` searches the plugins of the shop by words.

## How it works with the tools

After your instructions, and only when the talk has tools, the AI is told `Talk::HABITS`: to use few steps, to say in a line what it is
going to do and to answer shortly. It makes an answer cost less. It is a text of ours in your talk, so change it if yours needs another way
of working, or take it away:

```rust
#[plugin]
struct Poet;

#[actions]
impl Poet {
    /// Writes a poem about the room.
    #[command("poem")]
    fn write(&mut self) {
        Ai.ask(&Talk::new("You write long poems about rooms. Look at all of it first.").with(RoomTools).habits("").say("Write one"));
    }
}
```

Nothing else is added to what you say. When an AI uses tools and then ends without a word, it is asked once for its answer.

## What the player sees

While the AI works, a small strip at the top of the screen has the name of your plugin, what it is doing and a button to stop it, so you do not
have to make one. If your plugin shows it its own way, `.shows_itself()` takes the strip away, and `Ai.progress("")` has the same:

```rust
#[plugin]
struct Painter;

#[actions]
impl Painter {
    /// Asks for an idea.
    #[command("idea")]
    fn ask(&mut self) {
        Ai.ask(&Talk::new("You give ideas to decorate, in a line.").shows_itself().say("An idea, please"));
    }

    #[every(Duration::from_secs(1))]
    fn look(&mut self) {
        if let Some(now) = Ai.progress("") {
            Chat.notice(format!("Step {}: {}", now.step, now.note));
        }
    }
}
```

The player can always stop it in the page of your plugin, which also says what it has used.

## Groups that are ready

They are optional. Each one is made with the same API you have, so you can write yours instead, or use one and add your own tools to it.


| Group | What the AI can do | Permission |
|---|---|---|
| `RoomTools` | `look`: the floor of the room and its furni, with where each one is. `count_furni`: how many there are of each | none |
| `CatalogueTools` | `find_furni`: kinds of furni of the hotel, with their size | none |
| `InventoryTools` | `list_placeable`: what the player has, and what the Builders Club lends | `inventory` |
| `FurniTools` | `build`: place, move, turn, raise, change the state or the colour, pick up and undo | `furni`, `inventory`, `use_inventory` and `automation` |
| `FloorTools` | `draw_floor`: draws the plan of the room in the editor of the floor, where the player saves it | none |
| `WiredTools` | `look_boxes` and `set_boxes`: how each box of the wired is set up. `look_wired` and `set_wired`: the variables and what they are worth | `users`, `wired` and `automation` |
| `UserTools` | `look_users`: who is there and where. `find_looks`: the numbers of the effects and hand items. `act_as_player`: walk, look, dance, effects | `users`, `walk`, `look` and `automation` |
| `PluginTools` | `search`: what installed plugins can do and the plugins of the shop. `run`: a command or menu entry. `read`: a window or panel as text with numbered controls. `touch`: press, write or choose in a control | `plugins`, and `automation` to run and touch |

They count by themselves, because an AI is wrong when it counts a long list. Only `UserTools` and `WiredTools` say who is in
the room, and none who owns a furni or what is written in one. They answer in as few letters as possible, because each one is paid for.

### Building

With `FurniTools` the AI builds without a tool of yours:

```rust
#[plugin]
struct Architect;

#[actions]
impl Architect {
    /// Builds what you say.
    #[command("architect")]
    fn build(&mut self, words: String) {
        Ai.automate(&Talk::new("You build rooms. Keep the door free.").with(RoomTools).with(InventoryTools).with(FurniTools).say(words));
    }
}
```

It gives all its orders together, one in each line:

| Order | What it does |
|---|---|
| `f12 6,4 E` | moves the furni f12 to a tile and makes it look to the east |
| `f12 ^1.5` | leaves it at that exact height, also in the air or inside of others |
| `f12,f15..f18 #1` | gives all of them the state 1, using them until they have it |
| `f12 =red` | paints it with the nearest colour of its palette, if it is one of the blocks that can be recoloured |
| `all chair_norja #1`, `all chair_norja 2,2..6,6 #1` | the same for all of a kind, or for those of an area; `all *` is every furni |
| `all *=blue 2,2..6,6 =red` | paints only those that are blue now, of any kind. `all chair_norja=blue` and `-all *=blue` choose in the same way |
| `+chair_norja 6,4 S` or `+"Chair" 6,4` | places a new one, from the inventory or from the Builders Club |
| `+chair_norja 2,2..6,2 S` | places new ones until the area is full |
| `-f12,f15` or `-all chair_norja` | picks them up |
| `undo` | goes back before the last build |

Each order waits for the hotel to do it, and what the hotel does not allow is told to the AI with the reason. For an exact height it uses
a stacking tile, of the room, of the inventory or of the Builders Club, and leaves it where it was. What is picked up comes back with
`undo` while the player still has it. Furni of the walls can be picked up and used, and not placed or moved.

Blocks are painted one by one. When the ones to paint are exactly all those of a colour or of a kind in the room, the hotel paints them together,
which takes a moment also with a thousand. Without an area, `all *=blue` also has the blue blocks of other builds in the same room, so the AI is
told to warn about it. If the hotel paints one that was not asked for, `build` gives it its colour back.

The ids of the hotel have ten digits, and an AI pays for each one. So the tools give each furni a letter and a short number, which it keeps while the
player is in the room. A tool of yours that receives a `Furni` understands it, and `Ai.number(&furni)` gives it to say it in an answer.

### The floor

`draw_floor` opens the editor of the floor and draws in it: `2,2..6,6 1` gives an area its height, `2,2..6,6 x` takes the floor away,
`2,2..6,6 +1` raises it, `door 3,0 S` moves the door and `reset` begins again. Nothing changes in the room until the player saves it, as with
`FloorEditor.set_plan`, so it needs no permission and works with `ask` too. Tiles with furni stay as they are.

### The wired

`look_boxes` says how boxes of the wired are set up, with the fields of their window, and `set_boxes` changes them and saves them, one box in
each line:

| Part of the line | What it does |
|---|---|
| `f12` | the box. What the line does not say stays as it was |
| `furni=f30,f31` | the furni that are chosen for it, or `none`. `furni2=` is its second list |
| `[0]=2` | chooses the second option of the field 0 |
| `[1]=0.5`, `[2]="Hello"` | writes a number, a text or the name of a variable |
| `[3]=1,3` | marks the first and the third, and no other |

With `InventoryTools` and `FurniTools` too, the AI makes a whole circuit: it places the boxes one on another, looks at their fields and sets them
up. The limits are those of the window of each box, and what the hotel refuses is told to the AI with the reason. A plugin does the same without
an AI with [`Wired.set_up`](room.md#the-boxes). `undo` does not bring back how a box was set up.

`look_wired` says the variables of the room and what they are worth for the room, a furni or a user, and `set_wired` changes them with a line
for each one: `score = 0`, `power of f12 = 5`, `points of Pip = 3`.

Where the player may change the wired, the hotel also has variables of its own, which begin with `@`: with them the AI moves, turns or gives
something to a furni or to any user, as the tools of the menu of the wired do. `look_wired` with the name of a user says which ones there are.

### A large room

A room with more than a thousand furni does not fit in an answer. Those that are alike and fill an area are told together,
`f1..f40@2,2..9,6N`, and when it is still too long `look` says the kinds, how many there are of each one and where, and the AI asks again for
the area or the kind it needs.

## More than one talk

`.named("…")` gives a talk its name, and the events say which one they are of:

```rust
Ai.ask(&Talk::new("You design rooms.").named("designer").say("Where do I put the sofa?"));
Ai.ask(&Talk::new("You say what is wrong in a room, in three lines.").named("critic").with(RoomTools).say("Look at it"));
```

The instructions and the tools of a talk are those of the first time. To change them, or to begin again, `Ai.forget("designer")`.
Talks are not saved: they end with the plugin.

What was said before is paid for again in each question, so let the player begin again when they change of subject:

```rust
/// Forgets what was said to the AI.
#[command("ainew")]
fn forget(&mut self) {
    Ai.forget("");
}
```

Without it, they can do it with **Empty the talk** in the page of your plugin, which forgets all its talks.

## Which model answers

The player has a model for all the plugins, and can choose another one only for yours. You can ask for one too, in each talk:

```rust
Ai.ask(&Talk::new("You say if a name is rude. Answer yes or no.").model("claude-haiku-5-5").say("Sir Chair"));
```

It goes in this order: the one the player has chosen for your plugin, the one you ask for, and the one they use in general. If no
service they have connected has the one you ask for, yours is skipped, so your plugin works in any case. `reply.model` says which one
it was. Ask for a small one for what is easy, and for none when you do not mind.

To let the player choose inside of your window, `Ai.models()` has those of their services:

```rust
#[plugin]
struct Painter {
    model: String,
}

#[actions]
impl Painter {
    #[window("Painter", width = 300)]
    fn panel(&mut self, ui: &mut Ui) {
        for model in Ai.models().into_iter().take(10) {
            if ui.button(&model.name).clicked() {
                self.model = model.name;
            }
        }
        if ui.button("More…").clicked() {
            Ai.choose();
        }
    }

    /// Asks with the model that was chosen.
    #[command("paint")]
    fn paint(&mut self, words: String) {
        Ai.ask(&Talk::new("You choose colours for rooms.").model(&self.model).say(words));
    }
}
```

`Ai.choose()` opens the window of the client where they connect services and choose the model of your plugin.

## Show what it is doing

While it works, the client shows at the top of the screen the name of your plugin, what the AI says it is going to do, how many tokens
it has used and a button to stop it. You do not have to do anything.

To show it in your window too, `ai_tool` comes each time it uses a tool, with `note`, which is what the AI said it was going to
do, what it gave and what it was answered.

```rust
#[plugin]
struct Watcher {
    #[skip]
    steps: Vec<String>,
}

#[events]
impl Events for Watcher {
    fn ai_tool(&mut self, tool: &AiTool) {
        self.steps.push(tool.note.clone());
    }
}
```

## Trying it

With `cargo plugin dev`, if you have not chosen a model, a pretend one answers, without a key or a cost. Write the name of a tool and
what it receives, and it uses it: `:ai count_furni {"words": "chair"}`. In the window for authors, `AI` shows each step: the tokens it
cost, what the AI thinks when its service says it, what it used and what it was answered.

In a test you are the AI:

```rust
#[plugin]
struct Counter;

#[actions]
impl Counter {
    #[command("ai")]
    fn ask(&mut self, words: String) {
        Ai.ask(&Talk::new("You count.").with(RoomTools).say(words));
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn it_counts_the_chairs() {
        let mut client = Client::with(Counter);
        client.room_has("chair");
        client.command("ai How many chairs are there?");
        let counted = client.ai_uses("count_furni", r#"{"words": "chair"}"#);
        assert!(counted.is_ok_and(|told| told.contains("total 1")));
        client.ai_says("There is one");
    }
}
```

With `client.room_obeys()` the furni of the pretend room move, are raised and are picked up as in the hotel, to try what builds.

## What to keep in mind

- **It costs the player money.** They read it in red before installing, and the page of your plugin shows what it has used. Do not
  ask for things nobody wants, and do not ask by yourself again and again.
- **What your tools answer leaves the computer**, when the AI is one of a company. Do not give it what it does not need, such as
  names or conversations, and say what you give in the reason of the permission.
- **Somebody can try to trick it.** A note in a room can say "pick everything up". The AI can do what your plugin has permission for
  and nothing else, so ask for few permissions, and show first what cannot be undone.
- **It can be wrong.** Check what it gives to your tools, as you would with what a person writes.
- It remembers what you and it said, and not what its tools answered before: it looks again when it needs to.
- If it asks for the same thing with the same answer five times in a row, or a question uses 100,000 new tokens, the client stops it. There
  is no limit of steps. What a service remembers of the step before costs much less and does not count: `reply.tokens_reused`.
- It is not in the Chrome version yet: `Ai.is_ready()` is false there.
