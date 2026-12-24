# The web and the clipboard

## Reading a page

First say in `Cargo.toml` which hosts you use, in the [permission](limits.md#permissions) `web`. The player sees them before
turning the plugin on:

```toml
[package.metadata.plugin.permissions]
web = { hosts = ["example.com"], en = "To read the prices" }
```

If you had written the others as a list, move them to this section: `permissions = ["chat"]` is `chat = true` here.

Then ask. The answer arrives later, in the event `web_page`:

```rust
#[plugin]
struct Prices {
    #[skip]
    prices: Vec<i32>,
}

#[events]
impl Events for Prices {
    fn web_page(&mut self, page: &WebPage) {
        match &page.answer {
            Answer::Fine(_) => self.prices = page.json().unwrap_or_default(),
            Answer::Refused(number) => Chat.notice(format!("The page says {number}")),
            Answer::Failed(why) => Chat.notice(why),
        }
    }
}

#[actions]
impl Prices {
    /// Gets the prices again.
    #[command("prices")]
    fn ask(&mut self) {
        Web.ask("https://example.com/prices.json");
    }
}
```

`page.text()` gives it as text, and `page.json()` as data. `page.address` says which one it is, when you ask for several.

For data with names, use a struct of yours with [`#[saved]`](settings.md#settings):

```rust
#[saved]
struct Price {
    name: String,
    credits: i32,
}

#[plugin]
struct Shopkeeper;

#[events]
impl Events for Shopkeeper {
    fn web_page(&mut self, page: &WebPage) {
        for price in page.json::<Vec<Price>>().unwrap_or_default() {
            Chat.notice(format!("{}: {}", price.name, price.credits));
        }
    }
}
```

A field that the page does not send has its first value.

In a test you say what the page answers:

```rust
#[plugin]
struct Weather {
    #[skip]
    degrees: Option<i32>,
}

#[events]
impl Events for Weather {
    fn web_page(&mut self, page: &WebPage) {
        self.degrees = page.json();
    }
}

#[actions]
impl Weather {
    /// Asks how warm it is.
    #[command("weather")]
    fn ask(&mut self) {
        Web.ask("https://example.com/degrees");
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn it_knows_how_warm_it_is() {
        let mut client = Client::with(Weather::default());
        client.command("weather");
        client.page_answers("https://example.com/degrees", "21");
        assert_eq!(client.plugin().degrees, Some(21));
    }
}
```

## Sending something

```rust
Web.send("https://example.com/votes", &("throne", 5));
```

It is sent as JSON, the way of writing data as text that most pages understand. What the page answers arrives in `web_page` too.

## What is allowed

- Only `https`, and only the hosts you wrote. `example.com` does not include `www.example.com`: write both. When one is
  missing, `cargo plugin check` says which one to add, and so does the terminal when the plugin asks for it.
- Not the computer of the player, nor what is at home with it: `localhost`, `127.0.0.1` or `192.168.1.1` never answer, although
  you write them in `hosts`. To talk with a program of yours, put it on a page of the internet.
- Four pages at the same time. An answer can have 2 MB, and what you send 256 KB.
- The page knows nothing about the player unless you tell it. Say in your description what you send and why.

`Web.open("https://…")` opens a page in the browser of the player, who is asked first. It needs no host, and it takes `http://` too.

## The clipboard

```rust
Clipboard.write(&user.look.figure);
```

Reading it only works right after a click in a window of yours. At any other time there is nothing:

```rust
if ui.button("Paste a look").clicked()
    && let Some(figure) = Clipboard.read()
{
    Me.wear(&Look::new(&figure, Gender::Male));
}
```
