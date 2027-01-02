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
| `ui.rich(\|line\| …)` | a paragraph with words in bold, of another colour or that can be clicked: see [Words of several kinds](#words-of-several-kinds) |
| `ui.text("…")` | a paragraph. `.bold()`, `.small()`, `.centred()`, `.color(…)` |
| `ui.code("…")` | code, with letters of the same width in a dark box |
| `ui.title("…")`, `ui.separator()`, `ui.space(8)` | to separate things |
| `ui.header("…", \|ui\| …)` | a dark band at the top of the window with a large title and, on its right, what you draw. The tabs that come next are joined to it, and one without a title shows only its picture. `.color(…)` |
| `ui.frame(Color::BLUE)` | paints the frame of your window. In `Panel::Bottom` it paints the whole bar, with its tabs, its buttons and its menus, and what is written is dark when the colour is light |
| `ui.accent(Color::of(0xC13270))` | gives the window a colour of its own: its frame, its open tab, its titles, its links and its main button |
| `ui.fade_on_change(&self.page)` | when the value changes, the window passes from how it was to how it is now with a short fade |
| `ui.button("…")`, `ui.link("…")` | `.clicked()`. A button can ask first with `.confirm("…")`. `.main()` paints it green, for what the player comes to do, and `.danger()` red. `.icon(image!("icon.png"))` puts a picture in it, and `.busy(true)` says that it is working |
| `ui.toggle("…", &mut bool)` | a switch |
| `ui.input("…", &mut String)` | a field. `.placeholder("…")`, `.longest(20)`, `.lines(3)`, `.password()`. `.submitted()` says that Enter was pressed |
| `ui.slider("…", &mut number, 0..=100)` | `.step(5.0)` |
| `ui.number("…", &mut number, 0..=100)` | a field for a number, which changes with Enter or when it is left. `.decimals(1)`, and `.step(1.0)` for two arrows inside |
| `ui.choice("…", &mut value)`, `ui.radio("…", &mut value)` | one of an enum, in a menu or all at once |
| `ui.segments("…", &mut value)` | one of two to four of an enum, side by side |
| `ui.pick("…", &mut Option<Effect>, &Effect::all())` | one of some things with a name, or none: effects, users, friends, texts… `.none("As usual")` says how none reads |
| `ui.pick_text("…", &mut String, &list)` | one of some texts, always one |
| `ui.color("…", &mut Color)` | a colour |
| `ui.icon("…", &mut Option<Icon>, &[image!("icon.png")])` | an icon among yours, any furni that they drag there, or none |
| `ui.progress("…", 0.5)` | a bar, from 0 to 1 |
| `ui.alert(Tone::Warning, "…")` | a box of colour with something to read: `Tone::Info`, `Good`, `Warning` or `Danger`. `.button("…")` adds a button, and then it answers `.clicked()` |
| `ui.item("…", \|ui\| …)` | one thing of a list, with its buttons on the right: `.detail("…")`, `.icon(…)`, `.head(&look)`, `.active(true)`. See [Lists](#lists) |
| `ui.sortable(&mut list, \|ui, thing\| …)` | a list the player puts in order by dragging its rows |
| `ui.table(&list, \|table\| …)` | a table, put in order by the title of any column: see [Tables](#tables) |
| `ui.boxed(\|ui\| …)` | a box of the colour, border, corners and size you say, with what you draw inside: see [Boxes](#boxes) |
| `ui.across(\|ui\| …)` | things side by side in one line, which scrolls to the sides when they do not fit |
| `ui.scrollbar(Scrollbar::classic())` | the bar of everything that scrolls in the window: see [The scroll bar](#the-scroll-bar) |
| `ui.fold("…", \|ui\| …)` | a section that opens when its title is clicked |
| `ui.image(image!("icon.png"))` | a picture of yours |
| `ui.avatar(&look)` | an avatar. `.head()`, `.small()`, `.large()`, `.facing(Direction::South)`. It can also do something: `.effect(effect.number)`, `.holding(item.number)`, `.dancing(Dance::Rollie)`, `.sign(Sign::Heart)`, `.expression(Expression::Wave)`, `.posture(Posture::Sit)` |
| `ui.garments(LookPart::Hat, &mut look)` | every garment of a part, as in the editor of the client, to put one on a look. `.height(200)`. See [Try clothes on](recipes.md#try-clothes-on) |
| `ui.garment_colors(LookPart::Hat, &mut look)` | the colours of what the look wears in that part |
| `ui.furni_icon("…")`, `ui.badge("…")` | by their code |
| `ui.furni_view("…", look)` | a furni as it is in the room, turned, with a state and painted as its `FurniLook` says |
| `ui.slot(1)` | a square for one thing, which can be clicked, dragged to another and receive what goes with the pointer: `.furni("…")`, `.color(…)`, `.furni_view("…", look)`, `.image(…)`, `.badge("…")`, `.head(&look)`, `.label("1")`, `.count(3)`, `.active(true)`. It answers `touched()` |
| `ui.canvas(200, 100, \|draw\| …)` | a place where you draw what you want: see [A canvas](#a-canvas) |
| `ui.popup(&mut is_open, \|ui\| …)` | a small menu that comes out of what is drawn just before it, such as a slot. Its own slots can be dragged to the room too. It closes when the player clicks elsewhere |
| `ui.tab_behind("…")` | a tab of `Panel::Bottom` that is behind the open one, which is a `ui.group`. It answers `clicked()` |
| `ui.right_clicked()` | whether what is drawn just before it has just been clicked with the right button, such as a `ui.group` or a row. With a `ui.popup` after it, it is a menu |

| `ui.tab_style(…)` | how the tabs of the window look: see [Styles](#styles) |

All of them take `.tip("…")`, a text for when the pointer is over them. Almost all take `.style(…)`, to paint them as you want instead of
as the client does: see [Styles](#styles). All the ones that can be touched have
`.clicked()` or `.changed()`. The [reference](reference/interface.md) has the details.

A control with a value can have a line under it. `.help("…")` is always there and says how to use it. `.error_if(condition, "…")`
paints the control red while the condition is true, and says what is wrong and how to put it right:

```rust
let mut name = String::from("Garden");
let is_taken = name == "Garden";
ui.input("Name", &mut name).longest(20).error_if(is_taken, "There is one with this name. Choose another");
```

To add things one after another, ask a field whether Enter was pressed. It goes on being written, so empty it for the next one:

```rust
#[plugin]
struct Shelf {
    books: Vec<String>,
    #[skip]
    new: String,
}

#[actions]
impl Shelf {
    /// Opens the shelf.
    #[window("Shelf", width = 280)]
    #[command("shelf")]
    fn panel(&mut self, ui: &mut Ui) {
        if ui.input("Add a book", &mut self.new).submitted() && !self.new.is_empty() {
            self.books.push(std::mem::take(&mut self.new));
        }
        for book in &self.books {
            ui.text(book);
        }
    }
}
```

`cargo plugin gallery` opens the client with all of them and their code.

### Words of several kinds

`ui.rich` writes a paragraph whose words are not all the same. The spaces between them are yours:

```rust
ui.rich(|line| {
    line.text("Pip").bold();
    line.text(" sells a ");
    if line.link("Throne").clicked() {
        Chat.notice("120 credits");
    }
    line.text(" today").italic().color(Color::GREY);
});
```

Each part is [translated](assets.md#languages) on its own, with its spaces.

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

To add something to a window of the client with its same look, draw with its own pictures: `draw.client_image("…", corner)` takes
the same names as the `src` of a view, and `.color(…)` tints them. When a picture has several in one, `.part(from, size)` draws
only a part of it. `FloorPlan::color(height)` and `FloorPlan::color_when_taken(height)` are the colours of the editor of the
floor, and `ui.frame(Color::of(0xFF8D00))` paints the frame of your window. For its buttons and its order, write a
[view](assets.md#views): a `<canvas>` can go in it.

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

A list in a window with a height or that can be resized grows to fill the room left in the window with `.stretch()`.
The height given to `ui.list` is then the least it has:

```rust
let lines = ["Pip enters", "Pip: hello", "Ann: hi Pip"];
ui.list(300, |ui| {
    for line in lines {
        ui.text(line);
    }
})
.from_bottom()
.stretch();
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

### The scroll bar

Everything that scrolls has a thin bar on the right. `.scrollbar(…)` changes the one of a `ui.list`, of `ui.garments`, of
`ui.garment_colors` or of `ui.across`, and `ui.scrollbar(…)` all those of the window that do not have their own.
`Scrollbar::classic()` is the one of the client, with its arrows. You paint the parts you want with a [style](#styles), and the
others stay as they were:

```rust
let lines = ["One", "Two", "Three"];
ui.scrollbar(Scrollbar::classic());
ui.list(120, |ui| {
    for line in lines {
        ui.text(line);
    }
});
let thumb = Style::new().fade_sideways([Color::PINK, Color::RED]).round(6).inset(2).hovered(|style| style.color(Color::RED));
ui.across(|ui| {
    for user in Users.all() {
        ui.avatar(&user.look).small();
    }
})
.scrollbar(Scrollbar::new().width(16).track(Style::new().color(Color::WHITE).round(8)).thumb(thumb));
```

| | |
|---|---|
| `Scrollbar::new()`, `::classic()`, `::hidden()` | the thin one, the one of the client, or none: then it scrolls with the wheel or by dragging what it has |
| `.width(14)` | how thick it is, from 3 to 40 pixels |
| `.track(…)`, `.thumb(…)` | how the track and the part that is dragged are painted |
| `.buttons(16, …)`, `.button_pair(16, …, …)` | two buttons of this length, painted alike or each in its way. `Style::arrow` draws their arrows |
| `.buttons_together()`, `.without_buttons()` | both buttons at the end, or none |
| `.thumb_length(30)`, `.least_thumb(20)` | a thumb that always measures the same, or the least it measures |
| `.ends(4, 4)`, `.gap(6)` | the empty space at its ends, and between the bar and what it scrolls |
| `.before()` | on the left instead of on the right, or above instead of below in `ui.across` |
| `.over()` | over what it scrolls, without taking room |
| `.always()`, `.while_hovered()` | also when there is nothing to scroll, or only while the pointer is over it |

### One thing in each row

`ui.item` draws a thing of a list as the client does: its picture, its name, a line about it, and on the right what can be done
with it. `ui.sortable` lets the player drag the rows to put them in another order, and changes the order of your list. It says
`.changed()` when it does:

```rust
#[plugin]
struct Rounds {
    rooms: Vec<String>,
    open: String,
}

#[actions]
impl Rounds {
    /// Opens the rooms of the round.
    #[window("Rounds", width = 300)]
    #[command("rounds")]
    fn panel(&mut self, ui: &mut Ui) {
        for room in &self.rooms {
            let is_open = *room == self.open;
            let mut is_chosen = false;
            ui.item(room, |ui| is_chosen = ui.button("Choose").clicked()).detail("On the round").active(is_open);
            if is_chosen {
                self.open = room.clone();
            }
        }
        ui.fold("Order", |ui| {
            ui.sortable(&mut self.rooms, |ui, room| {
                ui.text(room);
            });
        });
    }
}
```

What the closure of `ui.sortable` draws goes side by side. In an item and in these rows, `ui.toggle("", …)` without a name is only
the switch.

## Boxes

`ui.boxed` is a box you give the look you want, for what has no control of its own: a card, a shelf, a place for something. It is as
wide as there is room and as tall as what it has, unless you say so. `.clicked()` makes the whole box a button. This is a wardrobe
of six places:

```rust
#[plugin]
struct Wardrobe {
    places: [Option<Look>; 6],
}

#[actions]
impl Wardrobe {
    /// Opens your wardrobe.
    #[window("Wardrobe", width = 200)]
    #[command("places")]
    fn wardrobe(&mut self, ui: &mut Ui) {
        ui.boxed(|ui| {
            ui.grid(3, |ui| {
                for place in &mut self.places {
                    let place_box = ui.boxed(|ui| {
                        if let Some(look) = place {
                            ui.avatar(look).small();
                        }
                    });
                    let place_box = place_box.color(Color::of(0xADADAD)).round(4).padding(0).width(32).height(56).middle();
                    if place_box.tip("Keep what I wear").clicked() {
                        *place = Me.user().map(|me| me.look);
                    }
                }
            });
        })
        .color(Color::of(0xCACACA))
        .border(Color::BLACK)
        .round(8);
    }
}
```

| | |
|---|---|
| `.color(…)`, `.border(…)` | its colour, and a thin line around it |
| `.round(8)` | how round its corners are. With 0 they are square |
| `.style(…)` | all of that and more, with a [style](#styles) |
| `.padding(8)` | the space between its edge and what it has |
| `.width(32)`, `.height(56)` | its size |
| `.middle()` | what it has goes in the middle from top to bottom |

### Styles

A `Style` says how something looks, with what CSS has. A colour or a picture alone is a style too: `.thumb(Color::RED)`. It goes in
`.style(…)` of a box, a button, a field, a row, a switch, a picture, an avatar, a list or `ui.header`, in `ui.tab_style(…)` for the tabs,
and in the parts of a [scroll bar](#the-scroll-bar). In a field it is its box, and in the others all of it.

```rust
let card = Style::new()
    .fade([Color::WHITE, Color::of(0xDDE7EE)])
    .border(Color::of(0x2B6CB0), 1)
    .round(8)
    .hovered(|style| style.color(Color::WHITE).border(Color::ORANGE, 2))
    .pressed(|style| style.opacity(70));
if ui.boxed(|ui| _ = ui.text("Open the garden")).style(card).clicked() {
    Chat.shout("The garden is open");
}
let blue = Style::new().color(Color::BLUE).round(10).ink(Color::WHITE).disabled(|style| style.color(Color::GREY));
if ui.button("Water it").style(blue).clicked() {
    Chat.shout("The garden has water");
}
```

| | |
|---|---|
| `.color(…)`, `.fade([…])`, `.fade_sideways([…])` | one colour, or several that pass one into another down or to the right |
| `.opacity(50)` | how much it is seen, from 0 to 100 |
| `.image(image!("card.png"))` | a picture over the colour, stretched. `.stretch_middle(6)` leaves 6 pixels of each side as they are, `.repeated()` repeats it and `.centred()` leaves it in the middle |
| `.border(…, 2)`, `.border_on(Side::Left, …, 4)` | the border of all the sides, or of one |
| `.round(8)`, `.round_each([8, 0, 8, 0])` | how round its corners are, all of them or each one. `.smooth()` gives them soft edges |
| `.inset(2)`, `.inset_each([…])` | the empty space around it |
| `.shadow(…, 2, 2)` | a shadow to the right and down |
| `.ink(…)` | the colour of what is written inside |
| `.arrow(…)` | the arrow of a button of a scroll bar |
| `.hovered(\|style\| …)`, `.pressed(…)`, `.disabled(…)` | what changes under the pointer, while it is pressed and when it cannot be used |
| `.focused(\|style\| …)`, `.chosen(…)` | what changes in a field while it is being written, and in the open tab or in an `ui.item` that is `.active(true)` |

Each state starts from how the style is so far and changes only what you say, so the states go at the end. What happens inside of
something happens to it too: a box is under the pointer while one of its buttons is. For many rows that look the same, make the style once before the loop
and give each one a `.clone()`: it costs less.

## Tables

Say what each column has for a row. The player clicks a title to put the rows in order by it, and once more to turn it round. The
numbers go on the right.

```rust
#[derive(Clone)]
struct Sale {
    name: &'static str,
    price: i32,
    change: i32,
}

#[plugin]
struct Prices {
    #[skip]
    sales: Vec<Sale>,
    #[skip]
    chosen: Option<usize>,
}

#[actions]
impl Prices {
    /// Opens the prices.
    #[window("Prices", width = 300)]
    #[command("prices")]
    fn panel(&mut self, ui: &mut Ui) {
        let clicked = ui
            .table(&self.sales, |table| {
                table.column("Furni", |sale| sale.name);
                table.column("Price", |sale| sale.price);
                table.column("Today", |sale| Cell::from(sale.change).reads(format!("{:+}", sale.change)));
            })
            .height(200)
            .clicked();
        if clicked.is_some() {
            self.chosen = clicked;
        }
    }
}
```

`.height(200)` makes the rows scroll under the titles when they do not fit. `.clicked()` says which one of your list was clicked,
wherever it is shown. A `Cell` can have a `.color(…)`, and with `.reads("…")` it is read in another way and keeps its place in the
order.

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

## An icon the player chooses

`Icon` is an image of yours, a furni or a badge, and an `Option<Icon>` is saved as any other field. `ui.icon` draws the ones you
offer. The first square is for none, and for any furni that the player drags to it from the inventory:

```rust
#[plugin]
struct Favourite {
    icon: Option<Icon>,
}

#[actions]
impl Favourite {
    #[window("Favourite", width = 260)]
    #[command("favourite")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.icon("Icon", &mut self.icon, &[Icon::from(image!("icon.png")), Icon::furni("throne")]);
        ui.slot(1).icon(self.icon.clone());
    }
}
```

`ui.slot(…)` and a tab of [the friend bar](places.md#the-friend-bar) show it with `.icon(…)`. The icons of `#[toolbar(…)]` and
`#[menu(…)]` are always images of the plugin.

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

When only a menu opens it, there is no need for the field: the window receives who it was opened on, after the `Ui`.

```rust
#[menu(Menu::Friend, "Their number")]
#[window("Friend", width = 200)]
fn about(&mut self, ui: &mut Ui, friend: Friend) {
    ui.text(format!("{} is the number {}", friend.name, friend.id));
}
```

Opened on another one, it shows them at once. It has them as they were when it was opened.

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
