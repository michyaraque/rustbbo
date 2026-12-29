# Windows

A window is a method that draws from top to bottom:

```rust
#[plugin]
struct Notes {
    #[default("Buy milk")]
    text: String,
    is_red: bool,
}

#[actions]
impl Notes {
    /// Opens your notes.
    #[window("Notes", width = 320)]
    #[command("notes")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.title("What you want to remember");
        ui.input("Note", &mut self.text).lines(3).longest(200);
        ui.toggle("In red", &mut self.is_red);
        if self.is_red {
            ui.text(&self.text).color(Color::RED);
        }
        if ui.button("Forget it").confirm("Do you want to forget the note?").clicked() {
            self.text.clear();
        }
    }
}
```

Controls that change something take `&mut` of a field, and change it. Buttons answer `clicked()`. That is all: there is
nothing to create first and nothing to update later.

## It runs many times

The method runs again after every click, whenever something happens to the plugin, and four times each second. So a
window always shows what is true now, and you never tell it to change:

```rust
ui.text(format!("{} people in the room", Users.all().len()));
```

For the same reason, give orders only inside of a `clicked()` or a `changed()`:

```rust
if ui.button("Shout").clicked() {
    Chat.shout("Here, inside");
}
// Chat.shout("Not here, outside");
```

The one outside would shout four times a second, so it is left out: the test fails there, and `cargo plugin dev` says the
line. This is so for everything others notice or the player hears and sees, such as walking, a sound or a notice.

You can still ask for what the window shows, such as `Progress.ask_quests()`. Do it once, and not each time:

```rust
#[plugin]
struct Goals {
    #[skip]
    quests: Option<Vec<Quest>>,
    #[skip]
    has_asked: bool,
}

#[events]
impl Events for Goals {
    fn quests(&mut self, found: &Quests) {
        self.quests = Some(found.all.clone());
    }
}

#[actions]
impl Goals {
    /// Opens your quests.
    #[window("Goals")]
    #[command("goals")]
    fn panel(&mut self, ui: &mut Ui) {
        if !self.has_asked {
            self.has_asked = true;
            Progress.ask_quests();
        }
        match &self.quests {
            Some(quests) => ui.text(format!("{} quests", quests.len())),
            None => ui.text("Looking for them…"),
        };
    }
}
```

## The controls

| | |
|---|---|
| `ui.text("…")` | a paragraph. `.bold()`, `.small()`, `.centred()`, `.color(…)` |
| `ui.title("…")`, `ui.separator()`, `ui.space(8)` | to separate things |
| `ui.frame(Color::BLUE)` | paints the frame of your window. In `Panel::Bottom` it paints the whole bar, with its tabs, its buttons and its menus, and what is written is dark when the colour is light |
| `ui.fade_on_change(&self.page)` | when the value changes, the window passes from how it was to how it is now with a short fade |
| `ui.button("…")`, `ui.link("…")` | `.clicked()`. A button can ask first with `.confirm("…")` |
| `ui.toggle("…", &mut bool)` | a switch |
| `ui.input("…", &mut String)` | a field. `.placeholder("…")`, `.longest(20)`, `.lines(3)`, `.password()` |
| `ui.slider("…", &mut number, 0..=100)` | `.step(5.0)` |
| `ui.number("…", &mut number, 0..=100)` | a field for a number, which changes with Enter or when it is left. `.decimals(1)`, and `.step(1.0)` for two arrows inside |
| `ui.choice("…", &mut value)`, `ui.radio("…", &mut value)` | one of an enum, in a menu or all at once |
| `ui.pick("…", &mut Option<Effect>, &Effect::all())` | one of some things with a name, or none: effects, users, friends, texts… `.none("As usual")` says how none reads |
| `ui.pick_text("…", &mut String, &list)` | one of some texts, always one |
| `ui.color("…", &mut Color)` | a colour |
| `ui.progress("…", 0.5)` | a bar, from 0 to 1 |
| `ui.image(image!("icon.png"))` | a picture of yours |
| `ui.avatar(&look)` | an avatar. `.head()`, `.facing(Direction::South)` |
| `ui.furni_icon("…")`, `ui.badge("…")` | by their code |
| `ui.furni_view("…", look)` | a furni as it is in the room, turned, with a state and painted as its `FurniLook` says |
| `ui.slot(1)` | a square for one thing, which can be clicked, dragged to another and receive what goes with the pointer: `.furni("…")`, `.color(…)`, `.furni_view("…", look)`, `.image(…)`, `.badge("…")`, `.head(&look)`, `.label("1")`, `.count(3)`, `.active(true)`. It answers `touched()` |
| `ui.canvas(200, 100, \|draw\| …)` | a place where you draw what you want: see [A canvas](#a-canvas) |
| `ui.popup(&mut is_open, \|ui\| …)` | a small menu that comes out of what is drawn just before it, such as a slot. It closes when the player clicks elsewhere |
| `ui.tab_behind("…")` | a tab of `Panel::Bottom` that is behind the open one, which is a `ui.group`. It answers `clicked()` |
| `ui.right_clicked()` | whether what is drawn just before it has just been clicked with the right button, such as a `ui.group` or a row. With a `ui.popup` after it, it is a menu |

All of them take `.tip("…")`, a text for when the pointer is over them. All the ones that can be touched have
`.clicked()` or `.changed()`. The [reference](reference/interface.md) has the details.

A menu of 10 options or more opens with a field to search them and shows 10 at a time, with a bar to scroll the rest.
Enter picks the first one found and Esc closes it.

A control for an enum of the client needs nothing else:

```rust
#[plugin]
struct Bell {
    #[default(Sound::Respect)]
    sound: Sound,
}

#[actions]
impl Bell {
    #[window("Bell")]
    fn panel(&mut self, ui: &mut Ui) {
        if ui.choice("Sound", &mut self.sound).changed() {
            self.sound.play();
        }
    }
}
```

For an enum of your own, add `Choice`:

```rust
#[derive(Clone, Copy, Default, PartialEq, Choice)]
enum Who {
    #[default]
    Everybody,
    OnlyMyFriends,
    #[label("Nobody at all")]
    Nobody,
}
```

The player reads "Everybody", "Only my friends" and "Nobody at all".

## Arranging them

Controls go one below another. To put them in another way:

```rust
ui.row(|ui| {
    ui.avatar(&user.look).head();
    ui.column(|ui| {
        ui.text(&user.name).bold();
        ui.text(&user.motto).small();
    });
});
ui.group("A box with a title", |ui| {
    ui.grid(2, |ui| {
        ui.text("One");
        ui.text("Two");
    });
});
```

`centred()` puts a text, an avatar or another picture in the middle of its line, such as a name under a head.

In a row each thing takes the width it needs, and what is left goes to the fields, the sliders and the other controls that
can fill it. When there are none the last text has it, so a button after a text is on the right. What does not fit goes
to the next line.

A row or a column can be clicked whole: ask it `.clicked()`. Its texts and pictures are then a part of it, and its buttons
go on being buttons.

```rust
if ui.row(|ui| {
    ui.furni_icon("throne");
    ui.text("Throne").bold();
}).clicked() {
    Chat.notice("The throne");
}
```

`ui.enabled(condition, |ui| …)` draws something that is grey while the condition is false.

## A canvas

For what the controls do not have, such as a board, a map, a chart or an editor. It has the width and the height you say, in
pixels, and the closure draws in it from back to front. Make the window 32 pixels wider than it, or its right side is cut:

```rust
ui.canvas(200, 100, |draw| {
    draw.rect((0, 0), (200, 100)).color(Color::WHITE);
    draw.line((10, 90), (190, 20)).width(2).color(Color::RED);
    draw.circle((190, 20), 5).color(Color::RED);
    draw.text("Today", (150, 30)).bold();
});
```

| | |
|---|---|
| `draw.line(from, to)` | `.width(2)` |
| `draw.path(points)` | a line through many points, such as the one of a chart. `.curved()`, `.width(3)`, `.fill_to(130)` fills under it |
| `draw.rect(corner, (width, height))`, `draw.circle(middle, radius)`, `draw.polygon([…])` | `.border(…)`, and `.round(6)` for the corners of a rectangle |
| `draw.text("…", corner)` | `.size(16)`, `.bold()`, `.centred()` |
| `draw.image(image!("tree.png"), corner)` | a picture of yours |
| `draw.furni("…", look, middle)`, `draw.furni_icon("…", middle)`, `draw.badge("…", middle)` | by their code |
| `draw.avatar(&look, middle)`, `draw.head(&look, middle)` | `.facing(Direction::South)` |

All of them take `.color(…)` and `.opacity(50)`. Without a colour, a shape or a text is black and a picture has its own.

Everything is made of whole pixels, as in the game. A path and a rectangle with round corners have soft edges, and `.smooth()`
gives them to a line, a circle or a polygon. Something with a number and `.glide()` slides to its new place instead of jumping: the
client moves it, and your plugin does not run for that. There is [a chart](recipes.md#a-chart) with all of it.

What you give a number with `.id(…)` can be touched, and `touched()` says what the player did and with which one. Something
`draggable` follows the pointer on its own, and your plugin only runs when it is left. This is a board with three pieces:

```rust
#[plugin]
struct Board {
    #[skip]
    pieces: [Point; 3],
}

#[actions]
impl Board {
    /// Opens the board.
    #[window("Board", width = 232)]
    #[command("board")]
    fn board(&mut self, ui: &mut Ui) {
        let touch = ui
            .canvas(200, 100, |draw| {
                draw.rect((0, 0), (200, 100)).color(Color::WHITE);
                for (number, piece) in (0..).zip(&self.pieces) {
                    draw.circle(piece, 12).color(Color::RED).id(number).draggable();
                }
            })
            .touched();
        if let Some((number, by)) = touch.and_then(|touch| touch.dropped()) {
            self.pieces[number as usize] = self.pieces[number as usize] + by;
        }
    }
}
```

A piece that you do not draw in its new place goes back to where it was. That is how a move is refused.

For the rest, `touch.gesture` says what happened and `touch.at` where. To paint, follow `touch.path`, which has the points
since the last time. A fast pointer jumps from one to the next: when you need all those in between, such as to fill squares, use
`touch.trail()`:

```rust
#[plugin]
struct Painter {
    #[skip]
    strokes: Vec<Vec<Point>>,
}

#[actions]
impl Painter {
    /// Opens the paper.
    #[window("Paper", width = 232)]
    #[command("paper")]
    fn paper(&mut self, ui: &mut Ui) {
        let touch = ui
            .canvas(200, 200, |draw| {
                draw.rect((0, 0), (200, 200)).color(Color::WHITE);
                for stroke in &self.strokes {
                    for pair in stroke.windows(2) {
                        draw.line(pair[0], pair[1]).width(2);
                    }
                }
            })
            .zoom(4)
            .touched();
        let Some(touch) = touch else { return };
        match touch.gesture {
            Gesture::Pressed => self.strokes.push(touch.path),
            Gesture::Dragged => self.strokes.last_mut().into_iter().for_each(|stroke| stroke.extend(&touch.path)),
            _ => {}
        }
    }
}
```

| | |
|---|---|
| `.zoom(4)` | the player sees it up to four times larger with the wheel, and moves it with the button of the wheel. You are always told the pixels of your drawing |
| `.movable()` | the button of the wheel moves it as far as there is something drawn, for a drawing larger than its canvas |
| `.drag_to_move()` | the same, and also by dragging where nothing has a number |
| `.sight(&mut self.sight)` | ties how it is seen to a `Sight`: see [Moving it from your buttons](#moving-it-from-your-buttons) |
| `.stretch()` | it is as wide as the window lets it, and as high as what is left in one with `height` or `resizable` |
| `.follow_pointer()` | tells also where the pointer is with no button down: `Gesture::Hovered` and `Gesture::Left` |
| `.follow_wheel()` | tells when the wheel turns: `Gesture::Wheel(steps)` |

### Moving it from your buttons

A `Sight` says how large the drawing is seen, which point is in the corner and how large the canvas is. The client writes it when the
player turns the wheel or stretches the window, and you change it from wherever you want:

```rust
#[plugin]
struct Map {
    #[skip]
    sight: Sight,
}

#[actions]
impl Map {
    /// Opens the map.
    #[window("Map", width = 432, height = 380, resizable = true)]
    #[command("map")]
    fn map(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            if ui.button("Closer").clicked() {
                self.sight.zoom_to(self.sight.zoom + 1);
            }
            if ui.button("See it whole").clicked() {
                self.sight.show((0, 0), (1000, 600), 4);
            }
            ui.text(format!("x{}", self.sight.zoom));
        });
        ui.canvas(400, 300, |draw| {
            draw.rect((0, 0), (1000, 600)).color(Color::WHITE).border(Color::BLACK);
        })
        .zoom(4)
        .movable()
        .stretch()
        .sight(&mut self.sight);
    }
}
```

### As the client draws it

To add something to a window of the client with its same look, draw with its own pictures: `draw.client_image("…", corner)` takes the
same names as the `src` of a view, and `.color(…)` tints them. `FloorPlan::color(height)` and `FloorPlan::color_when_taken(height)`
are the colours of the editor of the floor, and `ui.frame(Color::of(0xFF8D00))` paints the frame of your window. For its buttons
and its order, write a [view](assets.md#views): a `<canvas>` can go in it.

### When it has many things

The closure runs each time the window does, and with thousands of things that is too slow. Divide it in layers. A layer
only runs again when its key changes, and the key is everything the layer is drawn from. Here, when a tile of a line changes,
only that line is drawn again:

```rust
#[plugin]
struct Heights {
    #[skip]
    lines: Vec<Vec<u8>>,
}

#[actions]
impl Heights {
    /// Opens the map of the heights.
    #[window("Heights", width = 540)]
    #[command("heights")]
    fn map(&mut self, ui: &mut Ui) {
        ui.canvas(500, 500, |draw| {
            for (y, line) in (0..).zip(&self.lines) {
                draw.layer(line, |draw| {
                    for (x, height) in (0..).zip(line) {
                        draw.rect((x * 8, y * 8), (7, 7)).color(Color::rgb(height * 8, 90, 160));
                    }
                });
            }
        });
    }
}
```

When the key forgets something, the test of the plugin fails and says so. In the client that layer would go on as it was.

In the settings page of a plugin a canvas is only told about the left button.

## Keys of a window

`ui.key(…)` is a key that only works while the pointer is over that window:

```rust
#[plugin]
struct Counter {
    count: u32,
}

#[actions]
impl Counter {
    #[window("Counter")]
    fn window(&mut self, ui: &mut Ui) {
        ui.text(self.count);
        if ui.button("One more").clicked() || ui.key((Modifier::Ctrl, Key::U)) {
            self.count += 1;
        }
        if ui.key(Key::Delete) {
            self.count = 0;
        }
    }
}
```

There it goes before the same key of the client and of other plugins, so Ctrl + Z can undo what is done in your window. While
the player writes a text, the keys that edit it are for the text. For a key that works everywhere, use
[`#[key]`](places.md).

## Tabs

```rust
ui.tab("Protection", |ui| {
    ui.text("Shown first");
});
ui.tab("Room", |ui| {
    ui.text("Shown when it is clicked");
});
```

Tabs written one after another go together. Only the open one runs. When a window has nothing but tabs and they do not fit
in one line, they go in a column on the left, which stays in its place while the page scrolls. You do not have to do
anything: a window about 500 wide has room for it.

A tab can have a small picture beside its title, of up to 20 by 20, and a text for when the pointer is over it:

```rust
ui.tab("Keys", |ui| {
    ui.text("The keys you have chosen");
})
.icon(image!("icon.png"))
.tip("What each key does");
```

## Lists

`ui.list(height, …)` is a box that scrolls, with the wheel, its bar, or by holding a row and dragging it. A press that
dragged the rows is not a click. When its rows can change, wrap each one in `ui.id` with something that is
always the same for it. Without it, a click could go to the row that took its place. It gives back what is inside, so a row can still be asked:
`if ui.id(user.id, |ui| ui.row(|ui| …)).clicked()`.

```rust
#[plugin]
struct Shopping {
    things: Vec<String>,
    new: String,
}

#[actions]
impl Shopping {
    /// Opens the shopping list.
    #[window("Shopping", width = 280)]
    #[command("shopping")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.input("Add", &mut self.new);
        if ui.button("Add it").clicked() && !self.new.is_empty() {
            self.things.push(std::mem::take(&mut self.new));
        }
        let mut gone = None;
        ui.list(160, |ui| {
            for thing in &self.things {
                ui.id(thing, |ui| {
                    ui.row(|ui| {
                        ui.text(thing);
                        if ui.link("Remove").clicked() {
                            gone = Some(thing.clone());
                        }
                    });
                });
            }
        });
        self.things.retain(|thing| Some(thing) != gone.as_ref());
    }
}
```

A row cannot be removed while the list is being drawn. Keep which one it was and remove it afterwards, as here.

A chat or a log reads with the newest line at the bottom. `.from_bottom()` opens the list at its end and keeps it there as
rows arrive. When the player scrolls up to read, it stays where they left it, and it follows the new rows again once they
scroll back to the end:

```rust
let lines = ["Pip enters", "Pip: hello", "Ann: hi Pip"];
ui.list(300, |ui| {
    for line in lines {
        ui.text(line);
    }
})
.from_bottom();
```

To load older rows as the player scrolls up, ask `.reached_top()`. It is true once when they get to the top. Draw the older
rows above the ones there were: the row they were reading stays where it was, so the list seems to go on forever. Each row
in `ui.id` keeps that place, as for any list that changes.

```rust
let mut shown = 50;
let wants_older = ui.list(300, |ui| {
    for number in 0..shown {
        ui.id(number, |ui| ui.text(format!("Line {number}")));
    }
})
.from_bottom()
.reached_top();
if wants_older {
    shown += 50;
}
```

## Opening and closing it

```rust
#[plugin]
struct Welcome;

#[events]
impl Events for Welcome {
    fn room_entered(&mut self) {
        Self::PANEL.open();
    }
}

#[actions]
impl Welcome {
    #[window("Welcome")]
    fn panel(&mut self, ui: &mut Ui) {
        if ui.button("Close").clicked() {
            Self::PANEL.close();
        }
    }
}
```

`PANEL` is the name of the method in capitals. A window that does not open is in
[When something fails](problems.md#my-window-does-not-open). The windows of the client are in the next section.

## The windows of the client

They are in `Page`: `Page::Inventory.open()`, `Page::Catalog.close()` and `Page::Navigator.is_open()`.

A few only open under some conditions: the list of furni needs rights in the room, for example. `unlock` lets one open always,
also with the commands and the buttons of the client, while your plugin is on:

```rust
#[plugin]
struct Lists;

#[events]
impl Events for Lists {
    fn started(&mut self) {
        Page::UserList.unlock();
        Page::FurniList.unlock();
    }
}
```

With it, `:chooser` and `:furni` work in every room. `lock` gives the conditions back, and so does stopping the plugin. They are
`UserList`, `FurniList`, `FloorEditor`, `Camera` and `WiredMenu`. The hotel has its own rules: it may send nothing to show in the
window, or refuse what is done in it.

`size` says how wide and high one is, and `resize` changes it: `Page::FloorEditor.resize(1300, 850)`. It works in the windows
that the player can stretch by their corner, and as far as they could.

## A window about one of many

There is one window for each method, and not one for each user or each furni. Keep in a field what it is about, and change
it: a window that was open shows the new one at once.

```rust
#[plugin]
struct Directory {
    #[skip]
    who: Option<User>,
}

#[actions]
impl Directory {
    /// Opens the page of somebody.
    #[menu(Menu::User, "Open their page")]
    #[command("who")]
    fn choose(&mut self, user: User) {
        self.who = Some(user);
        Self::PAGE.open();
    }

    #[window("Page", width = 260)]
    fn page(&mut self, ui: &mut Ui) {
        let Some(user) = &self.who else { return };
        ui.avatar(&user.look).head().centred();
        ui.text(&user.name).bold().centred();
        ui.text(&user.motto).small().centred();
    }
}
```

For something about whoever is selected, [a panel](places.md#panels) follows them alone.

## One question

For a yes or a no, or for one text, a whole window is too much:

```rust
#[plugin]
struct Farewell;

#[events]
impl Events for Farewell {
    fn answered(&mut self, answer: &Answered) {
        if answer.is_yes_to("Do you want to go home?") {
            Room.go_home();
        }
    }
}

#[actions]
impl Farewell {
    #[key(Key::F9)]
    fn ask(&mut self) {
        Windows.confirm("Do you want to go home?");
    }
}
```

`Windows.ask("Name?", "Pip")` asks for a text, with one already written. It arrives in `answer.text`.

If the question is about the method itself, [`#[confirm]` and `#[ask]`](places.md#asking-the-player-first) are shorter.

## Drawing it with HTML

When the controls are not enough, a window can be [a view of HTML and CSS](assets.md#views).
