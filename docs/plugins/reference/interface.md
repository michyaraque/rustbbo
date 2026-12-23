# Windows and drawings

This page is written from the code. Do not change it by hand.

What a method with `ui: &mut Ui` or `over: &mut Overlay` can use.

[Ui](#ui) · [Response](#response) · [Tab](#tab) · [TextPart](#textpart) · [ButtonPart](#buttonpart) · [FieldPart](#fieldpart) · [TogglePart](#togglepart) · [MenuPart](#menupart) · [ImagePart](#imagepart) · [SectionPart](#sectionpart) · [Image](#image) · [Opener](#opener) · [Overlay](#overlay) · [Place](#place) · [Shown](#shown) · [Anchor](#anchor)

## Ui

Where a view draws.

| Method | What it does |
|---|---|
| `row(view: impl FnOnce(&mut Self)) -> Response` | Puts what it draws side by side. It can be clicked whole: `if ui.row(\|ui\| …).clicked() { … }`. |
| `column(view: impl FnOnce(&mut Self)) -> Response` | Puts what it draws one below another, to use it inside a row. It can be clicked whole, as a row. |
| `grid(columns: u32, view: impl FnOnce(&mut Self))` | Puts what it draws in rows of so many equal columns. |
| `list(height: u32, view: impl FnOnce(&mut Self))` | A box of this height whose contents scroll: `ui.list(200, \|ui\| for note in &self.notes { ui.text(note); })`. |
| `group(title: impl ToString, view: impl FnOnce(&mut Self))` | A box with a title around what it draws. |
| `enabled(condition: bool, view: impl FnOnce(&mut Self))` | Draws something that can only be used while the condition is true, and is grey otherwise. |
| `id(key: impl Hash, view: impl FnOnce(&mut Self) -> R) -> R` | Tells apart the things of a list that can change, by something of each one that does not: `for user in Users.all() { ui.id(user.id, \|ui\| …); }`. It gives back what is drawn last, such as a row to ask `.clicked()`. |
| `open_tab(title: impl ToString)` | Goes to the tab with this title, among the ones that are drawn after it. |
| `tab(title: impl ToString, view: impl FnOnce(&mut Self)) -> Tab` | A tab. Those written one after another go together, and only the open one is drawn. When a window has only tabs and they do not fit in one line, they go in a column on the left that stays in its place. |
| `text(text: impl ToString) -> Response` | A paragraph. |
| `title(text: impl ToString)` | The title of a section. |
| `separator()` | A line between two sections. |
| `space(pixels: u32)` | An empty space of so many pixels. |
| `button(label: impl ToString) -> Response` | A button: `if ui.button("Reset").clicked() { … }`. |
| `link(label: impl ToString) -> Response` | A text that can be clicked. |
| `toggle(label: impl ToString, value: &mut bool) -> Response` | A switch that turns the value on and off. |
| `input(label: impl ToString, value: &mut String) -> Response` | A field to write a text. |
| `slider(label: impl ToString, value: &mut N, range: RangeInclusive<N>) -> Response` | A slider for a number between two others. |
| `choice(label: impl ToString, value: &mut T) -> Response` | A menu to pick one of an enum: yours with `#[derive(Choice)]`, or one of the client such as `Sound`. |
| `radio(label: impl ToString, value: &mut T) -> Response` | Shows every value of an enum at once, to pick one. For more than four, `choice` is shorter. |
| `pick_text(label: impl ToString, value: &mut String, options: &[String]) -> Response` | A menu to pick one of some texts that are only known while it runs, such as names. The value is the text. |
| `pick(label: impl ToString, value: &mut Option<T>, things: &[T]) -> Response<'_, about::Pick>` | A menu to pick one of some things that have a name, or none: `ui.pick("Effect", &mut self.effect, &Effect::all())`. |
| `color(label: impl ToString, value: &mut Color) -> Response` | A colour the user can change. |
| `progress(label: impl ToString, part: f32) -> Response` | A bar that fills up, from `0.0` to `1.0`. |
| `image(image: Image) -> Response` | A picture of the plugin, which can be clicked: `ui.image(image!("icon.png"))`. |
| `avatar(look: &Look) -> Response` | An avatar with this look, which can be clicked: `ui.avatar(&user.look)`. |
| `furni_icon(name: impl ToString) -> Response` | The icon of a furni by its name in the furni list, which can be clicked. |
| `badge(code: impl ToString) -> Response` | A badge by its code, which can be clicked. |
| `view(fill: impl FnOnce(&mut V) -> R) -> R` | Draws a view of the plugin written in HTML: `ui.view(\|panel: &mut Panel\| panel.name.input(&mut self.name));`. |

## Response

A widget that has just been drawn: what else it has, and what the user did with it.

| Method | What it does |
|---|---|
| `tip(text: impl ToString) -> Self` | Shows this text while the mouse is over it. |
| `clicked() -> bool` | The user has just clicked it. A row or a column that is asked this is one thing: a click on its texts and pictures is one on it, and its buttons, links, fields and switches go on being clicked on their own. |
| `changed() -> bool` | The user has just changed its value. |
| `centred() -> Self` | In the middle of its line, for a text, an avatar or another picture. |

Only for `text`:

| Method | What it does |
|---|---|
| `bold() -> Self` | In bold. |
| `small() -> Self` | With small letters, for what matters less. |
| `color(color: Color) -> Self` | With this colour. |

Only for `button`:

| Method | What it does |
|---|---|
| `confirm(text: impl ToString) -> Self` | Asks the user this question first. It only counts as clicked when they say yes. |

Only for `input`:

| Method | What it does |
|---|---|
| `placeholder(text: impl ToString) -> Self` | What it says while it is empty. |
| `longest(letters: u32) -> Self` | The most letters it takes. |
| `lines(count: u32) -> Self` | Makes room for several lines. |
| `password() -> Self` | Hides what is written, for a password. |

Only for `pick`:

| Method | What it does |
|---|---|
| `none(text: impl ToString) -> Self` | What the menu says for none of them. |

Only for `slider`:

| Method | What it does |
|---|---|
| `step(size: f64) -> Self` | The distance between two values. |

Only for `avatar`:

| Method | What it does |
|---|---|
| `facing(to: Direction) -> Self` | Where it looks. |
| `head() -> Self` | Only the head. |

## Tab

A tab that has just been drawn.

| Method | What it does |
|---|---|
| `icon(image: Image) -> Self` | Puts a small picture beside its title, of up to 20 by 20: `ui.tab("Keys", \|ui\| …).icon(image!("keys.png"))`. |
| `tip(text: impl ToString) -> Self` | Shows this text while the mouse is over its title. |

## TextPart

A text of the view.

| Method | What it does |
|---|---|
| `show(condition: bool)` | Shows it only while the condition is true. |
| `enable(condition: bool)` | Lets the user touch it only while the condition is true. |
| `clicked() -> bool` | The user has just clicked it. |
| `text(text: impl ToString)` | Writes something else in it. |

## ButtonPart

A button or a link of the view.

| Method | What it does |
|---|---|
| `show(condition: bool)` | Shows it only while the condition is true. |
| `enable(condition: bool)` | Lets the user touch it only while the condition is true. |
| `clicked() -> bool` | The user has just clicked it. |
| `text(text: impl ToString)` | Writes something else in it. |

## FieldPart

A field of the view to write a text.

| Method | What it does |
|---|---|
| `show(condition: bool)` | Shows it only while the condition is true. |
| `enable(condition: bool)` | Lets the user touch it only while the condition is true. |
| `clicked() -> bool` | The user has just clicked it. |
| `input(value: &mut String) -> bool` | Ties it to a value. It says whether the user has just changed it. |

## TogglePart

A switch of the view.

| Method | What it does |
|---|---|
| `show(condition: bool)` | Shows it only while the condition is true. |
| `enable(condition: bool)` | Lets the user touch it only while the condition is true. |
| `clicked() -> bool` | The user has just clicked it. |
| `toggle(value: &mut bool) -> bool` | Ties it to a value. It says whether the user has just changed it. |

## MenuPart

A drop-down menu of the view.

| Method | What it does |
|---|---|
| `show(condition: bool)` | Shows it only while the condition is true. |
| `enable(condition: bool)` | Lets the user touch it only while the condition is true. |
| `clicked() -> bool` | The user has just clicked it. |
| `choice(value: &mut T) -> bool` | Ties it to an enum. It says whether the user has just picked another value. |

## ImagePart

A picture of the view.

| Method | What it does |
|---|---|
| `show(condition: bool)` | Shows it only while the condition is true. |
| `enable(condition: bool)` | Lets the user touch it only while the condition is true. |
| `clicked() -> bool` | The user has just clicked it. |
| `image(image: Image)` | Shows another picture of the plugin. |

## SectionPart

A part of the view with other elements inside.

| Method | What it does |
|---|---|
| `show(condition: bool)` | Shows it only while the condition is true. |
| `enable(condition: bool)` | Lets the user touch it only while the condition is true. |
| `clicked() -> bool` | The user has just clicked it. |

## Image

A picture of a plugin.

| Method | What it does |
|---|---|
| `file() -> &str` | The name of its file, inside `images`. |

## Opener

A window of the plugin: the constant with the name of its method, in capitals.

| Method | What it does |
|---|---|
| `open()` | Opens it, or brings it to the front. |
| `close()` | Closes it. |

## Overlay

Where a method with `#[overlay]` draws.

| Method | What it does |
|---|---|
| `tile(tile: impl Into<Tile>) -> Place` | Something over a tile: `over.tile((4, 7)).text("Here");`. |
| `user(who: impl Into<Index>) -> Place` | Something above a user, a bot or a pet, or by its `index`: `over.user(&user).text("Friend");`. |
| `furni(furni: impl Into<FurniId>) -> Place` | Something above a furni: `over.furni(&furni).text("Here");`. |
| `corner(corner: Corner) -> Place` | Something in a corner of the room, which does not move. |
| `at(at: impl Into<Anchor>) -> Place` | Something that follows any of them. |

## Place

A place over the room: say what goes there.

| Method | What it does |
|---|---|
| `text(text: impl ToString) -> Shown` | A text. |
| `image(image: Image) -> Shown` | A picture of the plugin: `over.tile((4, 7)).image(image!("flag.png"));`. |
| `avatar(look: &Look) -> Shown` | An avatar with this look. |
| `head(look: &Look) -> Shown` | The head of an avatar with this look. |
| `line_to(to: impl Into<Anchor>) -> Shown` | A line from here to a tile, a user, a furni or a corner: `over.user(&me).line_to(&furni)`. |
| `paint(color: Color) -> Shown` | Paints the floor of the tile. |

## Shown

Something that is over the room: how it looks.

| Method | What it does |
|---|---|
| `color(with: Color) -> Self` | With this colour, for a text, a line or a tile. |
| `background(with: Color) -> Self` | Paints a box of this colour behind the text. |
| `width(pixels: u32) -> Self` | So many pixels thick, for a line. |
| `facing(to: Direction) -> Self` | Where an avatar looks. |
| `moved(right: i32, down: i32) -> Self` | Moves it some pixels to the right and down, or the other way with negative numbers. |
| `opacity(percent: u8) -> Self` | How much it covers what is behind, from 0 to 100. |

## Anchor

What a mark follows.

| One of | What it is |
|---|---|
| `Tile(Tile)` | The middle of a tile. |
| `User(i32)` | Above somebody of the room, by their `index`. |
| `Furni(FurniId)` | Above a furni, by its `id`. |
| `Corner(Corner)` | A corner of the room. The marks of the same corner go one below another. |
