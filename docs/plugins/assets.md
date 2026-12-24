# Images, languages and views

## Images

Put PNG files in the folder `images/` and use them by their name:

```rust
ui.image(image!("icon.png"));
over.corner(Corner::TopLeft).image(image!("icon.png"));
Notifications.show_with("Something happened", NotificationPicture::Image(image!("icon.png")));
```

If you write a name that is not there, the plugin does not compile, and the error tells you the closest one.

They are drawn at their own size, pixel by pixel. The largest side is 2048 pixels.

## Sounds

`Sound::` lists the sounds of the client:

```rust
Sound::CuckooClock.play();
Sound::CuckooClock.stop();
Volume::Music.set(50);
```

`stop()` cuts one that is playing. A plugin cannot bring sounds of its own.

A volume you set lasts while your plugin runs. The player gets theirs back when it stops, and what they move themselves wins.

## Languages

Write the plugin in English. Put the other languages in `texts/`, one file for each, with your text and how it is said:

```json texts/es.json
{
  "Stand still": "Quedarme quieto",
  "Do you want to forget the note?": "¿Quieres olvidar la nota?",
  "{} people in the room": "{} personas en la sala"
}
```

The code does not change. `ui.toggle("Stand still", …)` shows "Quedarme quieto" in the Spanish hotel. A text without a
translation stays as you wrote it.

The letters of the hotel have other drawings, such as a club, in the place of `«`, `»`, `„`, `“` and `”`. Write `"` instead, which in
these files is `\"`.

`{}` is whatever changes. `ui.text(format!("{} people in the room", 12))` is found too.

The name of the file is the language: `en`, `es`, `pt`, `de`, `fr`, `it`, `nl`, `fi` or `tr`.

**What is translated**: everything in your windows, panels and views, the titles, the entries of the menus, the text of an
icon, the questions, what you write over the room, `Chat.notice`, the notifications, and the line with `///` of a command
with the names of its arguments. The names of what the client has to choose from, such as the sounds and the keys in
`ui.choice`, are already in the language of the hotel.

**What is not**: what you say aloud, such as `Chat.say`, because others read it. When you want it, ask for it:

```rust
Chat.say(&Hotel.translate("Good night"));
```

**To see it**, open the client in that language with `cargo plugin dev --language es`, or take a picture with
`cargo plugin shot --language es`. `cargo plugin check` says which texts have no translation, and which translations are of
no text of the plugin. `cargo plugin check --texts` lists every one that is missing, as the lines to paste in the file.

The hotel has its own texts too, already in its language: `Hotel.text("navigator.title")`.

The name and the description of the plugin are translated in its [`Cargo.toml`](first-plugin.md#5-say-who-it-is).

### One and many

`format!("{count} people in the room")` says "1 people". Leave the code so, and say in `texts/` how that one reads. English can have
a file too, for this:

```json
{ "1 people in the room": "1 person in the room" }
```

That is `texts/en.json`. In `texts/es.json` go both:

```json
{
  "1 people in the room": "1 persona en la sala",
  "{} people in the room": "{} personas en la sala"
}
```

A text that is there letter by letter wins over the one with `{}`, so it also serves for "0 people in the room": "Nobody here".
Put only one number in each text: two of them would need every mixture.

## Views

A view is a window drawn with HTML and CSS, for when the usual controls are not enough. Put it in `views/`:

```html views/card.html
<div class="card">
  <p id="who" class="skin-3 weight-bold">Pip</p>
  <div class="line">
    <img src="icon.png"/>
    <input type="checkbox" id="still" class="skin-100"/>
  </div>
  <div id="more"><p class="skin-3">Only while the switch is on</p></div>
  <button id="go" class="skin-3 button-shiny-regular">Go</button>
</div>

<style>
.card { width: 280px; gap: 8px; padding: 10px; background-color: #dfeef4ff; }
.line { flex-direction: row; gap: 8px; align-items: center; }
#who { font-size: 16px; color: #235061; }
#still { width: 38px; height: 21px; }
#go { width: 120px; height: 28px; }
</style>
```

`#[view]` ties it to a struct, which gets a field for each `id`:

```rust
#[view("card.html")]
struct Card;

#[plugin]
struct Doorman {
    is_on: bool,
}

#[actions]
impl Doorman {
    /// Opens the card.
    #[window("Doorman", width = 300)]
    #[command("doorman")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.view(|card: &mut Card| {
            card.who.text(Me.about().map_or_else(String::new, |me| me.name));
            card.still.toggle(&mut self.is_on);
            card.more.show(self.is_on);
            if card.go.clicked() {
                Room.go_home();
            }
        });
    }
}
```

What each field can do depends on its element:

| Element | |
|---|---|
| `p`, `span`, `label`, `h1`… | `.text("…")` |
| `button`, `a` | `.clicked()`, `.text("…")` |
| `input` | `.input(&mut String)` |
| `input type="checkbox"` | `.toggle(&mut bool)` |
| `select` | `.choice(&mut value)`, for an enum |
| `img` | `.image(image!("icon.png"))` |
| any other, such as `div` | |

All of them have `.show(condition)`, `.enable(condition)` and `.clicked()`.

It is a part of HTML, not all of it. Every element is closed (`<img/>`), sizes are whole pixels, and things are arranged
with flexbox, the part of CSS that puts things in rows and columns. A picture is one of `images/`, by its name. The `id`s have to be good names for a field. The
[guide of the views of the client](../views.md) lists every element and property.
