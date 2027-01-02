# AI for plugins

Status: phases 1 to 4 are built, except for what [Left for later](#left-for-later) says. The guide for authors is
[An AI in your plugin](plugins/ai.md), and how it is made inside is in [inside.md](plugins/inside.md#the-ai). This page is the
design and what is pending.

A plugin can use an AI model: a designer of rooms, a helper that puts them in order, one that counts furni or prepares wired, a
guide, a game master, or what its author comes up with. The client gives the pieces. What is built with them, how it looks and how
much it does alone is the choice of each author.

## The idea

The model never touches the computer nor the client. It answers with text, or asks for a tool by its name with some data. A tool is
a method of the plugin.

```
plugin ──► client ──► model of the player
  ▲                       │
  └── #[tool] chairs() ◄──┘
```

There is one rule: **the AI of a plugin can do what the plugin can do, and nothing else.** A plugin has no terminal, no files of the
computer and no way to start a program, so its AI does not either. The permissions the player already accepts are the limit, and
there is not a second list of things that are forbidden.

This is the opposite of letting a plugin reach a program of the computer (`web.local`, pull request 58). There, the client cannot
know what the other program does with a message.

## Pieces that are ready

Nobody should have to write again how a room is read. Each group is added with one line, and is used or not.

| Group | Tools | Phase |
|---|---|---|
| `RoomTools` | the floor and the furni in one answer, by area or name, and totals | built |
| `CatalogueTools` | kinds of furni of the hotel, with their size | built |
| `InventoryTools` | what the player has and what the Builders Club lends | built |
| `FurniTools` | place, fill an area, move, turn, exact height, state, colour, pick up, undo | built |
| `PlanTools` | the same drawn before as ghosts, copy and mirror | 2 |
| `FloorTools` | draw the floor and the door in the editor, which the player saves | built |
| `WiredTools` | how each box is set up and setting it up, the variables and what they are worth, also those of the hotel that move furni and users | built |
| `UserTools` | who is there, and the avatar of the player | built |
| `PluginTools` | what other installed plugins can do, run their commands and menus, read their windows and panels as text and touch their controls, with the shop plugins not installed | built |

Each group needs the permissions of the calls it uses, and they are found in the program as always. They count in the client and
not in the model, which is wrong when it counts.

### Few tokens

With the first version a player put a room in order and it read 412,000 tokens, because each step sent everything again, with lists of
furni in JSON. Now:

- **What was said stays and what was looked at goes.** A new question takes with it the words of the player and the answers, 6,000
  letters at most, and not what the tools told. Inside of a question everything stays, because the services charge little for what does
  not change.
- **The player can empty it**: the page of each plugin has a button that forgets its talks, and a plugin does it with `Ai.forget`.
- **The tools answer in lines**: `chair_norja Silla sit: f1@6,3E f2@7,3N^1.5#1`. All the orders of a build go in one request.
- **Each furni has a short number** and not its id of ten digits: a list of a hundred goes from 1,659 tokens to 902, and the same for what the AI
  writes. Those of a kind go together, so that `f21..f28 =red` is enough for all of them. The letter tells it from
  a tile: without it a model wrote `-17,3` for the furni of that tile, and picked up two others.
- **Claude Code stays open during a question**, and only what is new is told to it.
- **What is new and what is reused are counted apart**, and a question stops at 100,000 new ones.

Putting the demo room in order, with Claude Code and Sonnet, used 7,500 new tokens and 9,500 reused ones, in 18 seconds.

Sixteen questions in a pretend room of 28 furni (counting, raising, lamps to the corners, a row of new chairs, filling an area and undoing it,
states, picking up, a floating tower, blocks in one colour and as a chessboard, a sofa that cannot be painted, a stage and a hole in the floor,
a scoreboard of wired, chairs around a table) give this, with the result checked in the room:

| Model | Right | New for each one | Reused | Written | Seconds |
|---|---|---|---|---|---|
| Sonnet, Claude Code | 16 of 16 | 1,260 | 6,400 | 420 | 4 |
| Haiku, Claude Code | 16 of 16 | 1,690 | 7,430 | 800 | 5 |
| Qwen 3.5 of 9B, LM Studio | 15 of 16 | 7,030 | it does not say | 1,010 | 16 |
| Gemma 4 E2B, LM Studio | 12 of 16 | 6,100 | it does not say | 740 | 12 |

It is one pass of each, and the small ones change from one to another. They are the ones that say what is missing in a tool:

- What is looked for comes in plural, without accents or in another language: when nothing is found, the answer says what there is.
- A model copies the example with its `CODE`, glues the parts as the list shows them (`f12@6,4E^2`), puts several orders in a line or between
  commas: what can only mean one thing is understood.
- "0 of 4 done" is read as done: it says "nothing was done".
- One reason is told once for all the orders that failed for it, with the way to go on.
- Without its own reasoning of the steps before, it repeats what it has done, so it is sent back.

### The plan

A plan is a list of changes drawn as ghosts. It is useful without AI too, for any plugin that builds.

```rust
plan.show();
plan.apply();
```

`apply` checks each step again, sends it at the pace of the hotel, waits for its answer and tells how it goes in `plan_step`. It can
be stopped, and undone: what was placed is picked up, what was moved goes back and the wired returns to what it was.

Showing it before applying is what the examples do and what we recommend. It is not an obligation: an author can apply as the model
goes, and the room is built in front of the player.

### Wired

`crates/client/src/modules/game_wired/elements` already has every box with its fields, its options and its limits, and `editor.rs`
turns a form into a `WiredUpdate` and checks it. `Wired.ask_box`, `Wired.set_up` and the event `wired_box` use both without a window, through
`game_wired/remote`: a field is what the window of the box shows, with its title, its options and its limits, so a new box works without
writing anything else. They are for any plugin, with AI or without, and need the permission `wired` and not `packets`, which also gives the
private messages.

## The model

The player connects as many services as they want, and each plugin can use a different model.

| Kind | Services | Address | Key |
|---|---|---|---|
| Of the internet | Anthropic, OpenAI, Google Gemini, OpenRouter, OpenCode, DeepSeek, Groq, Mistral, xAI | known by the client | needed |
| Compatible with OpenAI | any other | `https`, written by the player | if the service asks for it |
| Of this computer | Ollama, LM Studio | loopback with its port, which can be changed | none |
| Claude Code | the program `claude` that the player has installed | none | none: its own account |

Connecting one asks it for its models, which costs nothing and says whether the key is right. A model is then chosen from that list and
not written by hand.

Which one answers, in this order:

1. the one the player has chosen for that plugin;
2. the one the plugin asks for in the talk (`Talk::model`), if a connected service has it;
3. the one the player uses in general.

The plugin sees the names of the models and of their services, to offer them in a menu of its own, and never an address nor a key. So a
plugin with AI needs neither `web` nor a place to keep keys. When a model is chosen, a short question finds out whether it can use
tools. A key is only sent to the address it was written for, and what was said at one service is written again for another.

An author who wants a provider of their own still has `web`, as today.

### Claude Code

Under Anthropic, the player chooses between a key and the Claude Code they have installed. With it, the client starts `claude -p` for each
question, as it is published, and never sees its account: whoever has not signed in does it in Claude Code.

It is started without anything of its own: no tools (`--tools ""`), no servers, settings, hooks or skills (`--strict-mcp-config`,
`--restricted`, `--safe-mode`, `--disable-slash-commands`), without saving the session, and in an empty folder that is deleted afterwards. Its
answer has a fixed shape (`--json-schema`): a text, or the tools of the plugin it wants to use, which the client runs as with any other
service. It stays open until the question is answered, with the lowest effort, and is closed when the player stops it.

Before it is published: the page of Anthropic about legal matters lets somebody use the unmodified Claude Code with their own account,
recommends keys for products, and does not let a product route requests through the subscriptions of its users. It says nothing of a program
that starts `claude -p`. It has to be asked. Signing in with Claude from the client, or keeping its tokens, is forbidden there, and is not done.

The logos of the services are those of Lobe Icons (MIT). The marks belong to each company, and are only there to tell one from another.

## What the client keeps for itself

Few things, and all of them because a mistake there cannot be undone:

- **The key and the address.** The key goes to the credential store of the system: the Credential Manager of Windows or the Keychain of
  macOS. In Linux it stays in memory until the client closes. It is never in a file, in the log or in an error.
- **The way out.** A loopback address never goes through a proxy, and no address follows a redirect.
- **The permissions.** `ai` is new and read in red: "Use the AI you have chosen, which can cost you money, and tell it what
  the plugin can see". A tool that does what others notice needs `automation` and `Ai.automate(…)`, as a timer does.
- **The spending.** While an AI works, the top of the screen says for which plugin, what it is doing and how many tokens it has used, with a
  button to stop it. The page of each plugin has those since the client opened.
- **What already exists.** The floor is saved after a click, buying is accepted by the player, and the hotel receives 10 messages a
  second from a plugin, because with more it may close the connection.

There is no maximum of steps in a plan, of tools, of rounds or of conversations. A plan is drawn up to the 5000 ghosts a plugin may
have, and a longer one is applied the same. A conversation that repeats the same request with the same answer five times in a row is
stopped, because it is not going anywhere. So is a question that has used 100,000 new tokens: the player says whether it goes on.

Two risks stay, and the guide for authors has to tell them:

- A text of the room, such as a note or a name, can try to give orders to the model. The worst that can happen is what the plugin
  has permission for. Whoever asks for little risks little.
- With a provider of the internet, what the tools answer leaves the computer.

## Where it lives

| Piece | Place |
|---|---|
| Loop and formats of the providers, without network (sans-IO) except in `send.rs` and `native.rs` | `crates/assistant` |
| Requests and credential store | `crates/platform` |
| `#[tool]`, `Ai`, `Talk`, `Tools`, `Plan`, the calls of wired | `crates/plugins`, `crates/plugin_macros` |
| Answers to the calls, who talks with whom, spending | `client_plugins` |
| The services, their keys, who decides the model and the pretend one of the demo hotel | `crates/client/src/assistant` |
| The window to connect and choose | `client_assistant`. It opens from the options of the plugins, for all of them, and from the page of each one or with `Ai.choose()`, for that one |

A tool runs in the plugin, through the same `Desk` as the rest of its calls, so the permissions are checked where they are today.
All of it is added at the end of the tables, and the plugins people have go on working.

Each provider is an adapter between its format and our types. Anthropic uses its own API through its official library (`anthropic`),
without its network: it sends with ours, which only reaches public addresses with `https`. Its replies are kept and sent back whole,
with their thinking blocks, and the history only grows at the end: changing what was already said makes the next request fail.

In the browser it is not offered at first: the providers and Ollama have to allow the page (CORS), and there is no credential store.

## Left for later

Of phase 1:

- The text while it is being written. Today the answer arrives whole, and `ai_tool` tells what it is doing meanwhile.
- A limit of spending that the player chooses, and saving what was used when the client closes.
- Stopping the request itself: what was stopped is left out when it arrives, but the service has already done it. Claude Code is closed.
- The credential store of Linux, which needs some sixty more libraries.
- Placing and moving furni of the walls with `build`.

## Phases

1. **Talk.** Choosing the model, `Ai`, `#[tool]`, the permission, the pretend model and the groups of room, catalogue and
   inventory. Built.
2. **Build.** `FurniTools` and `FloorTools`, built. `Plan`, which shows the furni before, is pending.
3. **Wired.** Its calls and its group, built. An example that explains a setup and makes another is pending.
4. **Together.** A talk with `PluginTools` uses the other installed plugins through their commands, menus,
   windows and panels: it searches what they can do, runs a command or menu entry, reads a window or panel as text
   with numbered controls and touches them. Only the plugin with the talk declares the permission `plugins`; the
   other plugins run with their own permissions and without being asked for `automation`. Searches and reads work
   with `Ai.ask`; running and touching need `Ai.automate`. A chain of plugins cannot go back to one already in it. If
   what a plugin shows arrives later, the tool waits with `Told::Later`. The shop list is downloaded when a search
   needs it. Built.
5. **MCP.** A program such as Claude Code uses the tools of the plugins. It opens a port, so it is off until the player turns it on,
   listens only on `127.0.0.1`, asks for a token and refuses what comes from a page. That other program keeps its own tools: how to
   close them has to be proved first, and the conditions of each subscription read.

The client has no assistant of its own. It has the pieces and the examples: the best one will be a plugin.
