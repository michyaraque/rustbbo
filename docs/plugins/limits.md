# Permissions and limits

## Permissions

A plugin says in its `Cargo.toml` what it wants to have access to, as an app of a phone does with the camera:

```toml
[package.metadata.plugin]
permissions = ["chat", "walk"]
```

The player reads the list before turning the plugin on, and has to accept it. When a new version asks for something more, it
waits until they accept that too.

You do not have to know which ones you need. Write your plugin, and `cargo plugin dev` says it as soon as you use something, in
the terminal and in the box "To fix":

```
Cargo.toml, line 9: it uses chat and walk, and does not say so: under [package.metadata.plugin], write:
permissions = ["chat", "walk"]
src/lib.rs, line 14: the event `chat` needs the permission chat
src/lib.rs, line 21: `Me.walk` needs the permission walk
```

It goes on running meanwhile. `cargo plugin check` and `pack` do not let it pass, and they do not take one that you do not use
either. Copy the line and that is all. The [reference](reference/permissions.md) has all of them, with what is behind each one.

### Say why

A player trusts more when they know what it is for. Give each one a section of its own, and write it by language, like the name:

```toml
[package.metadata.plugin.permissions]
chat = { en = "To hear the word you choose", es = "Para oír la palabra que elijas" }
walk = { en = "To follow the user you choose", es = "Para seguir al usuario que elijas" }
friends = true
```

`true` is one without a reason. Write the list or the section, not both.

The player always reads first what the permission allows, in the words of the client, and under it: "The author says: To follow
the user you choose". A reason is one line of 120 letters at most, `en` is needed, and it cannot have links.

### Pages of the web

`web` always says which pages it asks for, why it needs them and what it does there, so it has a section of its own:

```toml
[package.metadata.plugin.permissions.web]
hosts = ["example.com"]
en = "To read the prices"
does = { en = "Reads the prices of the day from example.com" }
```

Here the reason is required, and so is `does`. The player reads the hosts, what the plugin may do with them and both lines of
yours, and the client refuses any other host, and any method or header the section does not list. [The web](web.md) tells the
rest.

### Where a permission comes from

- **A call.** `Me.wear(&look)` needs `look`.
- **An event.** `fn chat` needs `chat`.
- **A timer that acts by itself.** `timer.automate(…)` needs `automation`: see
  [In the name of the player](asking.md#in-the-name-of-the-player).
- **An AI that acts.** `Ai.automate(…)` needs `automation`, and its tools the permission of what they do: see
  [An AI in your plugin](ai.md).
- **What a command receives.** A method with `user: User` and a `#[command]` looks for the user by name, so it needs
  `users`.

The client does not only trust what you write: it reads from the program itself what it uses. One that does more than it says
is not installed, whether it comes from the list, from a file or from the folder. One that says more than it does gets nothing for it.

Ask for little. A plugin that only needs what it does is accepted sooner.

Things that need no permission: drawing windows, showing notifications and notices, changing how the room is seen,
playing sounds, and saving files of its own.

## What a plugin can never do

- Spend money. It can open the window that asks whether to buy, and only the player can accept it.
- See the password, the ticket, the email or the cookies of the player, nor the key of the AI they have chosen.
- Read files of the computer, or the settings of other plugins.
- Do something that needs a permission it does not declare.
- Ask for pages that are not in its `Cargo.toml`, or of the network at home.
- Do with a command, its own or of another plugin, what it has no permission for.
- Change what a moderator says. It can hide it, with the permission `moderator_alerts`.
- Pass a window of its own for one of the client: every window has the icon of its plugin in the title.
- Change, cover or take away what a window of the client has. It can add a [panel](places.md#panels) of its own at the end.
- Stop the clicks on the windows, take the command `:plugins` or stop its window or the settings from opening, so the player
  can always turn it off.

## Limits

Nobody who writes a normal plugin gets near them. They are there for the ones that go wrong.

| | |
|---|---|
| Work in each picture of the screen | 4 milliseconds at most among all the plugins. What does not fit goes on in the next one |
| Work of one method | up to some seconds in all. One that does not end is stopped |
| An answer the client waits for, such as whether a line of the chat is hidden | 30 milliseconds. After that the client goes on without it |
| Work in two seconds | a bit less than one, and all the plugins together a bit more than one. The windows of the one that takes the most are drawn less often until it takes less |
| Memory | 32 MB |
| Messages to the hotel | 10 each second, and 30 in one go after a pause, of 32 KB at most. The rest are dropped |
| Orders to the client, such as sounds and notices | 100 each second, and 300 in one go |
| Alerts, the question of whether to buy and the one of leaving for a page | 3, and one more each 10 seconds. After the player uses the plugin, 3 again |
| Questions with `Windows.confirm` and `Windows.ask` | 3 waiting for an answer |
| Timers | 64 at the same time, the shortest one of 50 milliseconds |
| `#[every]` | the shortest one, a tenth of a second |
| Files | 200, and 8 MB among all of them |
| Pages | 4 at the same time, 2 MB each answer |
| Talks with the AI | 64, and five minutes for each answer. The same request with the same answer five times in a row ends it |
| A window | 1500 controls, 300 options in a menu, 10,000 letters in a text and 20 views in HTML |
| The canvases of a window | 10,000 things drawn among all of them, with 50,000 points, 50,000 letters and 500 avatars or furni, and 2000 pixels a side. The rest is left out. With more than some hundreds, use [layers](windows.md#when-it-has-many-things) |
| Images | PNG, of 2048 pixels a side, and 32 million pixels among all of them |
| Methods | 500, with 2000 places |
| Over the room | 500 marks |
| Ghosts | 5000 |
| What the plugin weighs | 32 MB and 2000 files |

A long method does not stop the client, but the plugin does one thing at a time: the clicks, events and timers that come
meanwhile wait for it, in order, and its windows stay as they were. If you have a lot to do, do a bit of it each time with
[a timer](asking.md#timers), so that it answers sooner.

The room can change between two pictures. After a long calculation, ask again for what you are going to use.

A plugin that does not end is started again once, with its settings. If it happens again, it is paused and does nothing
more until the player starts it. With Developer mode it is paused the first time, so that you see why. The client and the
other plugins go on.
