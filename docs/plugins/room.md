# The room

## Where you are

```rust
if let Some(room) = Room.info() {
    Chat.notice(format!("{}, of {}", room.name, room.owner));
}
```

Whose it is: `Room.is_mine()` says whether it is yours, `Room.can_build()` whether you may move the furni of others, and
`room.owner` is the name of the owner.

`Room.info()` is `None` when you are not in a room. Many calls answer an `Option` for the same reason.

A tile is `Tile { x, y }`. `x` grows to the right and front of the screen, and `y` to the left and front. `Me.tile()` is
yours, `Direction::East.from(tile)` is the one beside another, and `tile.distance_to(other)` counts the steps between two.

## Who is in it

```rust
for user in Users.all() {
    if user.is_friend && user.is_away {
        Chat.notice(format!("{} is asleep", user.name));
    }
}
```

| | |
|---|---|
| `Users.all()`, `Room.bots()`, `Room.pets()` | everybody |
| `Users.named("Pip")` | the one with this name |
| `Users.selected()` | the one the player has selected |
| `Me.user()` | you |

`user.spot()` tells where somebody is: `spot.tile`, `spot.height`, `spot.direction` and `spot.pose`, which says whether they
are sitting. It is `None` when they have left. A bot and a pet have it too, and yours is `Me.tile()`.

```rust
if let (Some(user), Some(me)) = (Users.selected(), Me.tile())
    && let Some(spot) = user.spot()
{
    Chat.notice(format!("{} is {} steps away", user.name, spot.tile.distance_to(me)));
}
```

What you get is a picture of that moment. Ask again to know how things are now.

A `user` has fields, such as `user.motto` and `user.look`, and methods for what you can do to them, such as
`user.whisper("hi")` and `user.respect()`. Write `user.` to see them.

There are two numbers in a user. `user.id` is their account and never changes. `user.index` is their place in this room
and is another one each time they enter. Remember people by their `id`.

## What is in it

```rust
for lamp in Furniture.named("Table Lamp") {
    if lamp.state == 0 {
        lamp.use_it();
    }
}
```

| | |
|---|---|
| `Furniture.all()` | every furni, on the floor and on the walls |
| `Furniture.named("…")` | those with a name or a code |
| `Furniture.near(tile, 1)` | those of the floor around a tile |
| `Furniture.selected()`, `Furniture.under_pointer()` | the one the player points to |
| `furni.now()` | the same one, as it is now |
| `furni.spot()` | where it is, on the floor or on a wall |

A `Furni` is one of the floor or one of the wall, and both are moved in the same way. `furni.spot()` says where it is and
`furni.move_to(…)` takes it to another place, where you have rights. On the floor a place is a tile. On a wall it is a `WallSpot`:
the tile behind the wall, which of its two walls, and how many pixels it is to the right (`across`) and down (`down`).

```rust
if let Some(furni) = Furniture.selected() {
    match furni.spot() {
        Some(FurniSpot::Floor(tile)) => furni.move_to(Direction::East.from(tile)),
        Some(FurniSpot::Wall(spot)) => furni.move_to(WallSpot { down: spot.down - 1, ..spot }),
        None => {}
    }
}
```

The hotel answers with `furni_moved`, and leaves it where it was when it cannot be there.

Some blocks of the Builders Club can change their colour. `furni.palette()` has the ones a furni takes, and it is empty for
the furni that cannot change:

```rust
if let Some(block) = Furniture.selected() {
    block.recolor(Color::rgb(146, 209, 61));
}
```

`block.recolor_alike(Alike::KindAndColor, color)` paints together all the ones of the room that are like it, by their colour, their kind or
both. It also paints those somebody placed for something else, so use `recolor` with each one to paint only some of them.

`Furniture.carry_like(look)` turns and paints what goes with the pointer, and the next ones like it:

```rust
Inventory.place_many("throne");
Furniture.carry_like(FurniLook { direction: Some(Direction::South), ..FurniLook::default() });
```

`Furniture.carry_anywhere()` also shows it where the hotel does not let it be, and a click there tells `place_furni` without leaving
anything. `place.fits()` says whether it fits. With a stacking tile it can be left there: `tile.move_to(place)` takes the tile,
`tile.set_stack_height(1.5)` gives it its height, and `owned.place_looking(place, direction)` puts the furni on it.
`Furniture.carried_spot()` says where what goes with the pointer would be left now, and how high.
`Inventory.place_lent_at(name, place, look)` does the same with one of the Builders Club. The hotel answers each step with
`furni_moved` or `furni_added`.

`furni.class` is its kind: its name, its code, its size. The name changes with the language of the hotel and the code
does not, so save the code. `FurniClass::named("throne")` finds any kind of the hotel, even when there is none in the
room.

## Changing how you see it

Nobody else sees these changes. All of them go back when the plugin stops.

```rust
Things::Bots.hide();
Things::Friends.outline(Color::GREEN);
user.tint(Color::PINK);
furni.opacity(40);
```

They work on one user, bot, pet or furni, on a kind of furni, and on `Things`, which are many at once. What enters
later is included: with `Things::Bots.hide()` a bot that comes in ten minutes is not seen either.

| | |
|---|---|
| `hide()`, `show()` | the clicks go through what is hidden |
| `opacity(50)` | from 0 to 100 |
| `click_through()`, `clickable()` | whether the clicks go through it or stop at it |
| `tint(color)`, `outline(color)` | a glass of a colour, or a line around |
| `pretend_effect(&effect)`, `pretend_hand_item(&item)` | something you do not need to have |
| `pretend_direction(direction)`, `pretend_dance(dance)` | looking to another side, or dancing |
| `pretend_state(1)` | a furni in another state, such as on or open |
| `hide_name()`, `show_name()` | the name over a user, bot or pet when the pointer is on it |
| `hide_friend_name()`, `show_friend_name()` | the green name of a friend in the room |
| `cursor(Cursor::Help)` | another pointer when the mouse is on it |
| `clean()` | as usual again |

**The last one wins.** This hides everybody but one:

```rust
Things::Users.hide();
user.show();
```

**`clean()` leaves one user or one furni as usual**, even when it was painted with others: here `user.clean()` would show
them too. `Things::Users.clean()` takes away only what was painted on `Things::Users`, and leaves what you painted on
others, such as `Things::Friends`.

**Who can be clicked.** `click_through()` lets the clicks reach what is behind, and `clickable()` makes them stop, also when
the player has chosen to click through the avatars:

```rust
Things::Me.click_through();
Things::Users.click_through();
Things::Friends.clickable();
furni.click_through();
```

To decide it in each click, listen to [`click`](events.md) and look at its `target`: `click.cancel()` leaves it without effect.

To do several at the same time, use a `Paint`:

```rust
furni.paint(&Paint::new().opacity(50).outline(Color::RED).click_through());
```

The room itself is in `Scenery`:

```rust
Scenery.light(Color::BLUE, 90);
Scenery.background(Color::rgb(20, 10, 60));
Scenery.hide_walls();
```

### Lights and air

A `Light` lights the floor, the walls, the furni and the users around it. It goes on a tile, a user, a bot, a pet or a furni, and
follows them:

```rust
#[plugin]
struct Lantern {
    #[skip]
    light: Option<LightId>,
}

#[actions]
impl Lantern {
    /// Turns your lantern on or off.
    #[command("lantern")]
    fn toggle(&mut self) {
        if let Some(light) = self.light.take() {
            return light.remove();
        }
        let Some(me) = Me.user() else { return };
        self.light = Some(Light::on(&me).color(Color::rgb(255, 170, 80)).reach(5.0).flicker(20).show());
    }
}
```

| | |
|---|---|
| `.color(…)`, `.strength(percent)` | 100 is like a lamp, and 200 is the most |
| `.reach(tiles)`, `.height(tiles)` | how far it reaches, and how high it is over what it is on |
| `.flicker(percent)` | how much it trembles, like a flame |

`show` gives back the light that is in the room: `light.change(&other)` moves or changes it, and `light.remove()` turns it off.

An `Atmosphere` is the air of the whole room. What it does not say stays as the player has it:

```rust
Atmosphere::new().ambient(Color::rgb(110, 140, 255), 105).contrast(108).vignette(35).show();
Scenery.usual_atmosphere();
```

| | |
|---|---|
| `.ambient(color, brightness)` | the light where no lamp reaches, from 0 (dark) to 255 |
| `.lamps(percent)`, `.halo(percent)` | how strong the lamps of the room are, and how much they glow |
| `.brightness(…)`, `.contrast(…)`, `.saturation(…)` | 100 is as usual, up to 200 |
| `.tint(color)`, `.vignette(percent)` | a glass of that colour, and dark edges |

They work even when the player has the lights of the rooms off, but not in a computer without a graphics card.
`Scenery.light(color, brightness)` is like the dimmer of the room.

`Scenery.clean_all()` puts everything as it was. And `Camera` moves and turns the view: `Camera.set_zoom(Zoom::Double)`,
`user.follow()`.

`class.show_ghost(tile, direction, state)` shows a furni that is not there. Only you see it and nobody can touch it. The
ghosts go away when you leave the room. A furni of the wall hangs on the wall behind that tile: on the left one when it looks
to the `East`, and on the right one when it looks to the `South`.

`class.ghost(tile)` begins one with its height and its paint, such as to show a pile before building it:

```rust
#[plugin]
struct Pile;

#[actions]
impl Pile {
    /// Shows a pile of two in front of you.
    #[command("pile")]
    fn pile(&mut self, class: FurniClass) {
        let Some(tile) = Me.tile() else { return };
        let ghost = class.ghost(Direction::East.from(tile)).direction(Direction::East).opacity(50);
        ghost.clone().height(0.0).show();
        ghost.height(1.0).outline(Color::GREEN).show();
    }
}
```

The height is in tiles from the floor of the room, like `furni.height`. Without it, the ghost stands on what there is on the tile.

`show` gives back the ghost that is in the room: `shown.change(&ghost.height(1.5).tint(Color::RED))` moves or paints that one
alone, and `shown.remove()` takes it away.

These changes are not saved. Save what the player chose, and ask for them in `settings_changed`:

```rust
#[plugin]
struct Alone {
    is_on: bool,
}

#[events]
impl Events for Alone {
    fn settings_changed(&mut self) {
        if self.is_on { Things::Users.hide() } else { Things::Users.clean() }
    }
}

#[actions]
impl Alone {
    /// Hides everybody else, or shows them.
    #[command("alone")]
    fn toggle(&mut self) {
        self.is_on = !self.is_on;
    }
}
```

## Ways, and walking without waiting

`user.way_to(tile)` says which tiles a user, a bot or a pet would step on to get somewhere, around the furni and the people.
`Room.way(from, to)` is the one between any two tiles. They are empty when there is no way.

```rust
if let Some(me) = Me.user() {
    let way = me.way_to((4, 7));
    Chat.notice(format!("It is {} steps away", way.len()));
}
```

`user.walk_ahead(&way)` shows somebody walking before the hotel says so. This one moves your avatar as soon as you click:

```rust
#[plugin]
struct Hurry;

#[events]
impl Events for Hurry {
    fn walk(&mut self, step: &mut Walk) {
        if let Some(me) = Me.user() {
            me.walk_ahead(&me.way_to(step.tile));
        }
    }
}
```

Only you see it, and the hotel has the last word. It goes two tiles ahead at most, takes the way of the hotel when it is another
one, and goes back when a second passes without an answer. In the event `walk`, nothing is shown if the walk is not sent.

## The wired of the room

`Wired.can_edit()` says whether the player may change the wired here. Where they may, a value of the room, a user or a furni is
changed with its name, or with its number for the ones of the hotel, such as the altitude of a furni in hundredths of a tile:

```rust
if Wired.can_edit() {
    furni.set_wired_value("points", 10);
    furni.set_wired_value("-123", 150);
}
```

It needs the permission `wired`. The names are known after `Wired.ask_variables()`. The hotel answers by changing the value or
by moving the furni, which `wired_value` and `furni_moved` tell.

`furni.state` is the number of what a furni draws, and the wired have their own: the pieces of a water draw how they join the others
around them, and all of them can have the same state. To show, copy or change the state as the wired do, ask for it and use the
one of the wired:

```rust
furni.ask_wired_values();
if furni.wired_value("@state") == Some(0) {
    furni.set_wired_value("@state", 1);
}
```

What you ask for arrives a moment later, at the event `wired_values`, and only where you may see the wired.

### The boxes

A box of the wired is read and set up without opening its window, with the same fields and limits. Ask how it is, and change it when it arrives:

```rust
fn wired_box(&mut self, answer: &WiredAnswer) {
    let (Some(found), Some(lamp)) = (&answer.found, Furniture.named("Lamp").pop()) else { return };
    if found.picked == [lamp.id] {
        return;
    }
    if let Some(delay) = found.field("Delay (seconds)") {
        Wired.set_up(found.furni, &WiredChange::new().pick(&[&lamp]).write(delay.number, 0.5));
    }
}
```

`.pick(…)` chooses its furni, `.choose(…)` an option, `.mark(…)` a box, `.write(…)` a number, a text or a variable, `.area(…)` a part of the
floor and `.tiles(…)` the tiles around something. Ask for as many boxes as you need together, also hundreds: the client sends them one after another
at a pace the hotel takes.

When something is not kept, or the window of the box would have asked the player if they are sure, `warning` says it. It is saved all the same.

`Wired.ask_box(furni)` asks for it, and the event `wired_box` brings the answer, also after `Wired.set_up`, with `problem` when it could not be
saved. The titles are in the language of the hotel, so use the `number` of a field, which is always the same in the boxes of a kind.
`wired_box` arrives again after saving: look first whether it is already as you want, or it never ends. `Wired.set_up` needs the permission `wired`.

### How much they work

A room can only do so much work, and keeps so many variables. `Wired.ask_load()` asks for it, and `wired_load` brings what it is now and the
most it can be. `Wired.ask_errors()` asks for what has failed, which arrives at `wired_errors`. Look at both before and after making something large:

```rust
fn wired_load(&mut self, load: &WiredLoad) {
    if load.is_heavy || load.cost > load.most_cost * 0.7 {
        Chat.notice("The wired of this room are near their limit");
    }
}
```


To put things one over another, `Room.floor_height(tile)` is the height of the floor and `furni.class.shape()` how much each kind
raises what is on it, and where it can look.

## Drawing over the room

```rust
#[overlay]
fn marks(&mut self, over: &mut Overlay) {
    for user in Users.all() {
        if user.is_friend {
            over.user(&user).text("Friend").color(Color::GREEN);
        }
    }
    over.tile((4, 7)).paint(Color::RED).opacity(50);
}
```

It runs several times each second, and at once when the pointer goes over something else, so what you draw beside it follows it.

First say where, then what, then how it looks. A tile is its two numbers, `(4, 7)`, or a `Tile` that the client gave you.
This is so everywhere: `Me.walk((4, 7))`, `Me.walk(furni_tile)`.

| Where | |
|---|---|
| `over.user(&user)`, `over.furni(&furni)` | above it. It follows them |
| `over.tile((4, 7))` | on a tile |
| `over.corner(Corner::TopLeft)` | in a corner, one below another |

| What | |
|---|---|
| `.text("…")` | `.color(…)`, `.background(…)` |
| `.image(image!("icon.png"))` | a picture of yours |
| `.avatar(&look)`, `.head(&look)` | `.facing(…)` |
| `.line_to(tile)`, `.line_to(&user)`, `.line_to(&furni)` | `.width(3)` |
| `.paint(color)` | the floor of a tile, under the furni and the people on it |

All of them take `.opacity(percent)`, and all but `.paint` take `.moved(right, down)`, in pixels.

The method runs [as often as that of a window](windows.md#it-runs-many-times), so give no orders in it either. The client
moves the marks with the room in between, so they do not lag behind. Everybody can click through them.

What is above somebody goes above the menu of the client too, while the player has it open.
