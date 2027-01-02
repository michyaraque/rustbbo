# Windows and drawings

This page is written from the code. Do not change it by hand.

What a method with `ui: &mut Ui` or `over: &mut Overlay` can use.

[Ui](#ui) · [Response](#response) · [Rich](#rich) · [Said](#said) · [Tone](#tone) · [Table](#table) · [Cell](#cell) · [Tabled](#tabled) · [Tab](#tab) · [TextPart](#textpart) · [ButtonPart](#buttonpart) · [FieldPart](#fieldpart) · [TogglePart](#togglepart) · [MenuPart](#menupart) · [ImagePart](#imagepart) · [SectionPart](#sectionpart) · [Image](#image) · [Opener](#opener) · [Overlay](#overlay) · [Place](#place) · [Shown](#shown) · [Anchor](#anchor)

## Ui

Where a view draws.

| Method | What it does |
|---|---|
| `row(view: impl FnOnce(&mut Self)) -> Response` | Puts what it draws side by side. It can be clicked whole: `if ui.row(\|ui\| …).clicked() { … }`. |
| `column(view: impl FnOnce(&mut Self)) -> Response` | Puts what it draws one below another, to use it inside a row. It can be clicked whole, as a row. |
| `grid(columns: u32, view: impl FnOnce(&mut Self))` | Puts what it draws in rows of so many equal columns. |
| `list(height: u32, view: impl FnOnce(&mut Self)) -> Response<'_, about::List>` | A box of this height whose contents scroll: `ui.list(200, \|ui\| for note in &self.notes { ui.text(note); })`. |
| `header(title: impl ToString, view: impl FnOnce(&mut Self)) -> Response<'_, about::Header>` | A dark band at the top of the window, from side to side, with a large title and, on its right, what it draws: `ui.header("My wardrobe", \|ui\| { … })`. It has to be the first thing of the window. When its tabs come next they are joined to the band, and one without a title shows only its picture, of up to 40 by 28. |
| `group(title: impl ToString, view: impl FnOnce(&mut Self))` | A box with a title around what it draws. |
| `fold(title: impl ToString, view: impl FnOnce(&mut Self))` | A section that is closed until the player clicks its title, for what is seldom needed: `ui.fold("Advanced", \|ui\| …)`. What it has inside only runs while it is open. |
| `tab_behind(name: impl ToString) -> Response` | A tab of `Panel::Bottom` that is behind the one of `ui.group`, which is the open one: `if ui.tab_behind("Walls").clicked() { … }`. Draw each one in its place, before or after the group. Elsewhere it is a row with its name. |
| `popup(is_open: &mut bool, view: impl FnOnce(&mut Self))` | A small menu that comes out of what is drawn just before it, such as a slot, while the condition is true. It turns false when the player clicks elsewhere: `ui.popup(&mut self.is_open, \|ui\| …)`. In the settings, it is drawn in its place. |
| `right_clicked() -> bool` | Whether the player has just clicked with the right button what is drawn just before it, or something inside of it: `ui.group("Page 1", \|ui\| …); if ui.right_clicked() { … }`. A slot says it in `touched()`. In the settings, it is never true. |
| `key(shortcut: impl Into<Shortcut>) -> bool` | Whether a key has just been pressed while the pointer is over this window: `if ui.key((Modifier::Ctrl, Key::Z)) { self.undo(); }`. There it goes before the same key of the client and of the other plugins, and anywhere else it does nothing. While a text is being written, the keys that edit it are for the text. One that writes a letter needs `Modifier::Ctrl` or `Modifier::Alt`. |
| `enabled(condition: bool, view: impl FnOnce(&mut Self))` | Draws something that can only be used while the condition is true, and is grey otherwise. |
| `id(key: impl Hash, view: impl FnOnce(&mut Self) -> R) -> R` | Tells apart the things of a list that can change, by something of each one that does not: `for user in Users.all() { ui.id(user.id, \|ui\| …); }`. It gives back what is drawn last, such as a row to ask `.clicked()`. |
| `open_tab(title: impl ToString)` | Goes to the tab with this title, among the ones that are drawn after it. |
| `tab(title: impl ToString, view: impl FnOnce(&mut Self)) -> Tab` | A tab. Those written one after another go together, and only the open one is drawn. When a window has only tabs and they do not fit in one line, they go in a column on the left that stays in its place. |
| `boxed(view: impl FnOnce(&mut Self)) -> Response<'_, about::Boxed>` | A box of the colour you want with what you draw inside, for whatever has no control of its own: a card, a shelf, a place for something. `ui.boxed(\|ui\| { ui.text("Empty"); }).color(Color::of(0xCACACA)).border(Color::BLACK).round(8)`. It is as wide as there is room and as tall as what it has, unless you say so, and it can be clicked whole. |
| `garments(part: LookPart, look: &mut Look) -> Response<'_, about::Clothes>` | Every garment of a part, as in the editor of the client, to put one on a look: `ui.garments(LookPart::Hat, &mut self.look)`. All of them can be chosen, also those of the club and those that are sold, which have their mark. Only the look you give changes: what your avatar wears stays as it is. |
| `garment_colors(part: LookPart, look: &mut Look) -> Response<'_, about::Clothes>` | The colours for what a look wears in a part, to change them: `ui.garment_colors(LookPart::Hat, &mut self.look)`. There is one palette for each area that can be coloured, and nothing when it has none. |
| `text(text: impl ToString) -> Response` | A paragraph. |
| `code(text: impl ToString)` | Code, or anything whose letters have to be in columns, with letters of the same width in a dark box. Long lines go on below: `ui.code("cargo plugin dev")`. It is never translated. |
| `title(text: impl ToString)` | The title of a section. |
| `separator()` | A line between two sections. |
| `frame(color: Color)` | Paints the frame of this window with a colour, instead of the one of the client: `ui.frame(Color::of(0xFF8D00))`. In `Panel::Bottom` it paints the whole bar, with its tabs, its buttons and its menus. |
| `accent(color: Color)` | Gives the window a colour of its own: its frame, its open tab, its titles, its links and its main button. `ui.accent(Color::of(0xC13270))`. What is written on it is dark when the colour is light, and titles are darkened until they are easy to read. `ui.frame` paints only the frame. |
| `fade_on_change(value: impl Hash)` | When this value changes, the window passes from how it was to how it is now with a short fade, such as when it shows another page or takes other colours: `ui.fade_on_change(&self.page);`. |
| `space(pixels: u32)` | An empty space of so many pixels. |
| `button(label: impl ToString) -> Response` | A button: `if ui.button("Reset").clicked() { … }`. |
| `link(label: impl ToString) -> Response` | A text that can be clicked. |
| `toggle(label: impl ToString, value: &mut bool) -> Response` | A switch that turns the value on and off. |
| `input(label: impl ToString, value: &mut String) -> Response` | A field to write a text. |
| `slider(label: impl ToString, value: &mut N, range: RangeInclusive<N>) -> Response` | A slider for a number between two others. |
| `number(label: impl ToString, value: &mut N, range: RangeInclusive<N>) -> Response<'_, about::Number>` | A field to write a number between two others. It changes when the user presses Enter or leaves the field, and not with each digit. |
| `choice(label: impl ToString, value: &mut T) -> Response` | A menu to pick one of an enum: yours with `#[derive(Choice)]`, or one of the client such as `Sound`. |
| `radio(label: impl ToString, value: &mut T) -> Response` | Shows every value of an enum at once, to pick one. For more than four, `choice` is shorter. |
| `segments(label: impl ToString, value: &mut T) -> Response` | Shows a few values of an enum side by side, as one button in parts: `ui.segments("View", &mut self.view)`. It is for two to four with short names, that the player changes often. |
| `pick_text(label: impl ToString, value: &mut String, options: &[String]) -> Response` | A menu to pick one of some texts that are only known while it runs, such as names. The value is the text. |
| `pick(label: impl ToString, value: &mut Option<T>, things: &[T]) -> Response<'_, about::Pick>` | A menu to pick one of some things that have a name, or none: `ui.pick("Effect", &mut self.effect, &Effect::all())`. |
| `color(label: impl ToString, value: &mut Color) -> Response` | A colour the user can change. |
| `progress(label: impl ToString, part: f32) -> Response` | A bar that fills up, from `0.0` to `1.0`. |
| `image(image: Image) -> Response` | A picture of the plugin, which can be clicked: `ui.image(image!("icon.png"))`. |
| `avatar(look: &Look) -> Response` | An avatar with this look, which can be clicked: `ui.avatar(&user.look)`. |
| `slot(number: u32) -> Slot` | A square for one thing, such as those of a quick bar or of a bag: a furni, a badge, somebody or a picture of yours. The player clicks it with any button, leaves on it what goes with the pointer, or drags it to another. The number says which one it is: `if let Some(touch) = ui.slot(1).furni("throne").count(3).touched() { … }`. |
| `canvas(width: u32, height: u32, draw: impl FnOnce(&mut Sketch)) -> Canvas` | A place of this width and height, in pixels, where you draw what you want and are told what the player does in it: a board, a map, a chart, an editor. `if let Some(touch) = ui.canvas(200, 100, \|draw\| { draw.circle((50, 50), 20).id(1); }).touched() { … }`. |
| `furni_icon(name: impl ToString) -> Response` | The icon of a furni by its name in the furni list, which can be clicked. |
| `furni_view(name: impl ToString, look: FurniLook) -> Response` | A furni by its name in the furni list, as it is in the room: `ui.furni_view("throne", FurniLook::default())`. |
| `badge(code: impl ToString) -> Response` | A badge by its code, which can be clicked. |
| `icon(label: impl ToString, value: &mut Option<Icon>, icons: &[T]) -> Response` | An icon the player chooses, or none: `ui.icon("Icon", &mut self.icon, &[image!("star.png"), image!("heart.png")])`. The first square is for none, and for any furni that they drag to it. |
| `item(title: impl ToString, controls: impl FnOnce(&mut Self)) -> Response<'_, about::Item>` | One thing of a list: its name, a line about it, a picture, and on the right what can be done with it. `ui.item(&room.name, \|ui\| if ui.button("Go").clicked() { … }).detail("12 users").icon(image!("door.png"))`. It can be clicked whole, as a row. |
| `alert(tone: Tone, text: impl ToString) -> Response<'_, about::Alert>` | A box of colour with something the player should read: `ui.alert(Tone::Warning, "You are missing 3 furni")`. |
| `rich(write: impl FnOnce(&mut Rich)) -> Response<'_, about::Rich>` | A paragraph with words in bold, of another colour or that can be clicked: `ui.rich(\|line\| { line.text("Pip").bold(); line.text(" sells a "); if line.link("Throne").clicked() { … } })`. |
| `scrollbar(bar: Scrollbar)` | The bar of everything in the window that is scrolled and does not have its own. |
| `across(view: impl FnOnce(&mut Self)) -> Response<'_, about::Across>` | Puts what it draws side by side in one line, which is moved to the sides with its bar, the wheel or by dragging it when it does not fit: `ui.across(\|ui\| for look in &self.looks { ui.avatar(look); })`. |
| `sortable(things: &mut Vec<T>, row: impl FnMut(&mut Self, &mut T)) -> Response` | Draws a list whose rows the player puts in another order by dragging them, and changes the order of yours: `ui.sortable(&mut self.steps, \|ui, step\| { ui.text(&step.name); })`. What the closure draws goes side by side, as in a row. It says `.changed()` when the order is another. |
| `tab_style(style: impl Into<Style>)` | Paints every tab of the window as you say. `Style::chosen` is for the open one. |
| `table(rows: &'t [T], columns: impl FnOnce(&mut Table<'t, T>)) -> Tabled` | A table with a row for each thing, that the player puts in order by any column: `ui.table(&self.sales, \|table\| { table.column("Furni", \|sale\| &sale.name); table.column("Price", \|sale\| sale.price); })`. |
| `view(fill: impl FnOnce(&mut V) -> R) -> R` | Draws a view of the plugin written in HTML: `ui.view(\|panel: &mut Panel\| panel.name.input(&mut self.name));`. |

## Response

A widget that has just been drawn: what else it has, and what the user did with it.

Only for `boxed`:

| Method | What it does |
|---|---|
| `color(color: Color) -> Self` | Its colour. |
| `border(color: Color) -> Self` | A thin line of this colour around it. |
| `round(pixels: u32) -> Self` | How round its corners are, in pixels. With 0 they are square. |
| `style(style: impl Into<Style>) -> Self` | How it is painted, with everything else a box can have: colours that pass one into another, a picture, a border on each side, a shadow, and how it changes under the pointer. It takes the place of its colour, its border and its corners. |
| `padding(pixels: u32) -> Self` | The empty space between its edge and what it has. |
| `width(pixels: u32) -> Self` | How wide it is, in pixels. |
| `height(pixels: u32) -> Self` | How tall it is, in pixels. |
| `middle() -> Self` | Puts what it has in the middle from top to bottom, when it is taller. |

Only for `button`:

| Method | What it does |
|---|---|
| `main() -> Self` | In green, for what the player comes to do in this window. One is enough: `ui.button("Save").main()`. |
| `danger() -> Self` | In red, for what cannot be undone. It goes well with `.confirm("…")`. |
| `icon(image: Image) -> Self` | Puts a small picture before its words, of up to 20 by 20. Without words it is a small square, and needs a `.tip("…")`: `ui.button("").icon(image!("trash.png")).tip("Delete")`. |
| `busy(is_busy: bool) -> Self` | While it is true, it says that it is working and cannot be clicked: `ui.button("Save").busy(self.is_saving)`. |
| `confirm(text: impl ToString) -> Self` | Asks the user this question first. It only counts as clicked when they say yes. |

Only for `clothes`:

| Method | What it does |
|---|---|
| `height(pixels: u32) -> Self` | How tall it is, in pixels. What does not fit is reached with the wheel or its bar. |

Only for `item`:

| Method | What it does |
|---|---|
| `detail(text: impl ToString) -> Self` | A line under its name, with small letters. |
| `icon(icon: impl Into<Option<Icon>>) -> Self` | A picture before its name: an image of yours of up to 40 by 40, `Icon::furni("throne")` or `Icon::badge("ADM")`. |
| `head(look: &Look) -> Self` | The head of somebody before its name. |
| `active(is_active: bool) -> Self` | Lights it up, for the one that is chosen or in use. |

Only for `alert`:

| Method | What it does |
|---|---|
| `button(label: impl ToString) -> Self` | A button inside of it, for what can be done about it: `if ui.alert(Tone::Danger, "…").button("Try again").clicked() { … }`. |

| Method | What it does |
|---|---|
| `help(text: impl ToString) -> Self` | A line under it, always there, that says how to use it: `ui.number("Pause", …).help("In milliseconds")`. |
| `error_if(condition: bool, text: impl ToString) -> Self` | While the condition is true, paints it red and says under it what is wrong and how to put it right: `ui.input("Name", &mut self.name).error_if(is_taken, "There is one with this name. Choose another")`. |
| `tip(text: impl ToString) -> Self` | Shows this text while the mouse is over it. |
| `clicked() -> bool` | The user has just clicked it. A row or a column that is asked this is one thing: a click on its texts and pictures is one on it, and its buttons, links, fields and switches go on being clicked on their own. |
| `changed() -> bool` | The user has just changed its value. |
| `centred() -> Self` | In the middle of its line, for a text, an avatar or another picture. |
| `scrollbar(bar: Scrollbar) -> Self` | Gives it a bar of its own. |
| `style(style: impl Into<Style>) -> Self` | Paints it as you say, instead of as the client does: `ui.button("Go").style(Style::new().color(Color::RED).ink(Color::WHITE))`. In a field it is its box, and in anything else all of it. |

Only for `header`:

| Method | What it does |
|---|---|
| `color(color: Color) -> Self` | The colour of the band, instead of the one of the frame but darker. |
| `style(style: impl Into<Style>) -> Self` | Paints the band as you say, with its title in the colour of `Style::ink`. |

Only for `text`:

| Method | What it does |
|---|---|
| `bold() -> Self` | In bold. |
| `small() -> Self` | With small letters, for what matters less. |
| `color(color: Color) -> Self` | With this colour. |
| `italic() -> Self` | Leaning, as the history of the chat writes its times. |

Only for `button`:

| Method | What it does |
|---|---|
| `main() -> Self` | In green, for what the player comes to do in this window. One is enough: `ui.button("Save").main()`. |
| `danger() -> Self` | In red, for what cannot be undone. It goes well with `.confirm("…")`. |
| `icon(image: Image) -> Self` | Puts a small picture before its words, of up to 20 by 20. Without words it is a small square, and needs a `.tip("…")`: `ui.button("").icon(image!("trash.png")).tip("Delete")`. |
| `busy(is_busy: bool) -> Self` | While it is true, it says that it is working and cannot be clicked: `ui.button("Save").busy(self.is_saving)`. |
| `confirm(text: impl ToString) -> Self` | Asks the user this question first. It only counts as clicked when they say yes. |

Only for `input`:

| Method | What it does |
|---|---|
| `placeholder(text: impl ToString) -> Self` | What it says while it is empty. |
| `longest(letters: u32) -> Self` | The most letters it takes. |
| `lines(count: u32) -> Self` | Makes room for several lines. |
| `submitted() -> bool` | The user has just pressed Enter in it, which goes on being written so that you can empty it for the next one: `if ui.input("Add", &mut self.new).submitted() { self.things.push(std::mem::take(&mut self.new)); }`. |
| `password() -> Self` | Hides what is written, for a password. |

Only for `number`:

| Method | What it does |
|---|---|
| `decimals(count: u32) -> Self` | How many decimals it has. A whole number has none and the others have two. |
| `step(size: f64) -> Self` | Adds two arrows inside of the field, which add or take this much. |

Only for `pick`:

| Method | What it does |
|---|---|
| `none(text: impl ToString) -> Self` | What the menu says for none of them. |

Only for `slider`:

| Method | What it does |
|---|---|
| `step(size: f64) -> Self` | The distance between two values. |

Only for `list`:

| Method | What it does |
|---|---|
| `from_bottom() -> Self` | Opens it at its end, and keeps it there as rows arrive, until the player scrolls up: for a chat or a log, with the newest at the bottom. |
| `stretch() -> Self` | Makes it as high as there is room left in the window, when the window has a height or can be resized. The height it was given is the least it has. |
| `reached_top() -> bool` | The player has just scrolled a list that starts at the bottom up to its top: the moment to put older rows above, which appear without moving what the player reads. |

Only for `avatar`:

| Method | What it does |
|---|---|
| `facing(to: Direction) -> Self` | Where it looks. |
| `head() -> Self` | Only the head. |
| `large() -> Self` | Twice as large and with its shadow, as in the editor of looks. |
| `small() -> Self` | Half as large, as in a wardrobe or a list of many. |
| `effect(number: u32) -> Self` | With an effect, by its number: `ui.avatar(&look).effect(effect.number)`. |
| `holding(number: u32) -> Self` | With something in its hand, by its number: `ui.avatar(&look).holding(item.number)`. |
| `dancing(dance: Dance) -> Self` | Dancing. |
| `sign(sign: Sign) -> Self` | Holding up a sign. |
| `expression(expression: Expression) -> Self` | Making a gesture, again and again. |
| `posture(posture: Posture) -> Self` | Standing up or sitting down. |
| `face() -> Self` | Only the face, as small as the chat shows it beside what somebody says: for a line of a chat or a log. |

| Method | What it does |
|---|---|
| `help(text: impl ToString) -> Self` | A line under it, always there, that says how to use it: `ui.number("Pause", …).help("In milliseconds")`. |
| `error_if(condition: bool, text: impl ToString) -> Self` | While the condition is true, paints it red and says under it what is wrong and how to put it right: `ui.input("Name", &mut self.name).error_if(is_taken, "There is one with this name. Choose another")`. |
| `tip(text: impl ToString) -> Self` | Shows this text while the mouse is over it. |
| `clicked() -> bool` | The user has just clicked it. A row or a column that is asked this is one thing: a click on its texts and pictures is one on it, and its buttons, links, fields and switches go on being clicked on their own. |
| `changed() -> bool` | The user has just changed its value. |
| `centred() -> Self` | In the middle of its line, for a text, an avatar or another picture. |
| `scrollbar(bar: Scrollbar) -> Self` | Gives it a bar of its own. |
| `style(style: impl Into<Style>) -> Self` | Paints it as you say, instead of as the client does: `ui.button("Go").style(Style::new().color(Color::RED).ink(Color::WHITE))`. In a field it is its box, and in anything else all of it. |

Only for `header`:

| Method | What it does |
|---|---|
| `color(color: Color) -> Self` | The colour of the band, instead of the one of the frame but darker. |
| `style(style: impl Into<Style>) -> Self` | Paints the band as you say, with its title in the colour of `Style::ink`. |

## Rich

A paragraph whose words are not all written in the same way: `line.text("Pip").bold(); line.text(" is here");`.

| Method | What it does |
|---|---|
| `text(text: impl ToString) -> Said` | Goes on with these words. Spaces are yours: `line.text(" sells a ")`. |
| `link(text: impl ToString) -> Said` | Goes on with words that can be clicked: `if line.link("Throne").clicked() { … }`. |

## Said

Some words that have just been written in a `ui.rich`.

| Method | What it does |
|---|---|
| `bold() -> Self` | In bold. |
| `italic() -> Self` | Leaning. |
| `color(color: Color) -> Self` | With this colour. |
| `clicked() -> bool` | The user has just clicked them. Only for a `link`. |

## Tone

What a box of `ui.alert` is about, which gives it its colour.

| One of | What it is |
|---|---|
| `Info` | Something to know or to do, in blue. |
| `Good` | Something that has gone well, in green. |
| `Warning` | Something to be careful with, in yellow. |
| `Danger` | Something that is wrong, in red. |

## Table

The columns of a table: `table.column("Price", |sale| sale.price)`.

| Method | What it does |
|---|---|
| `column(title: impl ToString, cell: impl Fn(&'t T) -> C)` | Adds a column with this title, and says what it has for each row: a text, a number or a `Cell`. The player clicks the title to put the rows in order. |

## Cell

What a column says of a row: a text or a number. A number goes on the right, and the rows are put in order by it.

| Method | What it does |
|---|---|
| `color(color: Color) -> Self` | With this colour: `Cell::from(sale.change).color(Color::RED)`. |
| `reads(text: impl ToString) -> Self` | Reads as this text and keeps its place in the order: `Cell::from(3).reads("+3")`. |

## Tabled

A table that has just been drawn.

| Method | What it does |
|---|---|
| `height(pixels: u32) -> Self` | Its rows take this height together and scroll under the titles. |
| `clicked() -> Option<usize>` | The place, in the list you gave, of the row the player has just clicked: `if let Some(at) = ui.table(…).clicked() { … }`. |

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
| `active(condition: bool)` | Shows it pressed while the condition is true, for the tool that is in use. |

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
| `pick_text(value: &mut String, options: &[String]) -> bool` | Ties it to one of some texts that are only known while it runs. It says whether the user has just picked another one. |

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
