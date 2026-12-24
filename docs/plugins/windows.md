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
| `ui.button("…")`, `ui.link("…")` | `.clicked()`. A button can ask first with `.confirm("…")` |
| `ui.toggle("…", &mut bool)` | a switch |
| `ui.input("…", &mut String)` | a field. `.placeholder("…")`, `.longest(20)`, `.lines(3)`, `.password()` |
| `ui.slider("…", &mut number, 0..=100)` | `.step(5.0)` |
| `ui.choice("…", &mut value)`, `ui.radio("…", &mut value)` | one of an enum, in a menu or all at once |
| `ui.pick("…", &mut Option<Effect>, &Effect::all())` | one of some things with a name, or none: effects, users, friends, texts… `.none("As usual")` says how none reads |
| `ui.pick_text("…", &mut String, &list)` | one of some texts, always one |
| `ui.color("…", &mut Color)` | a colour |
| `ui.progress("…", 0.5)` | a bar, from 0 to 1 |
| `ui.image(image!("icon.png"))` | a picture of yours |
| `ui.avatar(&look)` | an avatar. `.head()`, `.facing(Direction::South)` |
| `ui.furni_icon("…")`, `ui.badge("…")` | by their code |

All of them take `.tip("…")`, a text for when the pointer is over them. All the ones that can be touched have
`.clicked()` or `.changed()`. The [reference](reference/interface.md) has the details.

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

`ui.list(height, …)` is a box that scrolls. When its rows can change, wrap each one in `ui.id` with something that is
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

For something about whoever is selected, [a box beside the room](places.md#a-box-beside-the-room) follows them alone.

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
