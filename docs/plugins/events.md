# Events

An event is a method that the client runs when something happens. Write the ones you want inside `#[events]`:

```rust
#[plugin]
struct Greeter {
    greeted: u32,
}

#[events]
impl Events for Greeter {
    fn user_entered(&mut self, user: &User) {
        self.greeted += 1;
        Notifications.show(format!("{} is here", user.name));
    }
}
```

Write `fn ` inside the `impl` and the editor lists all of them. They are also in the
[reference](reference/events.md). The client only wakes your plugin for the ones you write, so the others cost nothing.

## Before and after

Look at what the event receives.

**`&mut` means that it has not happened yet.** You can stop it:

```rust
fn walk(&mut self, step: &mut Walk) {
    if Modifier::Shift.is_held() {
        step.cancel();
    }
}
```

You can also change it. This one shouts everything you say:

```rust
fn speak(&mut self, speech: &mut Speech) {
    if speech.voice == Voice::Say {
        speech.voice = Voice::Shout;
    }
}
```

The fields that can be changed say "You can change it" in their description. Changing one of the others does nothing.

**`&` means that it already happened.** You can only know about it:

```rust
fn arrived(&mut self, arrived: &Arrived) {
    Chat.notice(format!("You are at {}", arrived.tile));
}
```

If you do not need to look at it, leave it out: `fn arrived(&mut self)`.

## What a cancelled event does

It does not happen: the avatar does not walk, the line is not shown, the window does not open. Whoever comes next does not
hear of it either: your own [parts](parts.md), and then the plugins after yours.

Those who came before have heard of it, because it could still happen. So do not count with these events. For what did
happen there is one with `&`: `moved` after `walk`, `chat` with `line.is_mine` after `speak`, `room_entered` after
`enter_room`.

Sometimes stopping something is only half of what you want. Do the other half yourself:

```rust
fn double_click(&mut self, click: &mut DoubleClick) {
    if let Some(user) = click.target.user() {
        user.open_profile();
        click.cancel();
    }
}
```

A click on a window is told too, but it cannot be cancelled. Otherwise the player could not turn your plugin off.

## Events that answer you

Some events only arrive after you ask for something. `Users.ask_profile(id)` asks, and `profile` brings the answer.
[Asking and waiting](asking.md) explains them.

## Good to know

- `settings_changed` runs when the plugin starts and each time a setting changes. It is the place to
  [make the client do what they say](settings.md#doing-what-they-say).
- `started` runs before it, once each time the plugin starts. With `started.is_first` it is the first time ever, before
  anything was saved: the moment to say hello, or to open your window.
- `room_entered` also arrives when your plugin starts and you are already in a room. It is the place to prepare things. When
  you count visits, leave that one out: `if entered.was_here { return; }`.
- `user_entered` is for those who come after you. Those who were already in the room are in `Users.all()`, so look at
  them in `room_entered`.
- `key_pressed` does not tell what is typed in the chat. For a key of your own use [`#[key]`](places.md#a-key).
- What your plugin does itself, such as a notification or a sound, does not wake its own `notification` or `sound`.
- Many events need a [permission](limits.md#permissions). The reference says which.
