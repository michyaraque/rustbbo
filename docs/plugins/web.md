# The web and the clipboard

## Reading a page

A plugin that uses the internet says so in its own section of `Cargo.toml`: the hosts it reaches, why it needs them and what
it does there. The player reads all of it before installing, and the client lets the plugin reach nothing else:

```toml
[package.metadata.plugin.permissions.web]
hosts = ["example.com"]
en = "To show the prices of the market in the chat"
does = { en = "Reads the prices of the day from example.com" }
```

The reason (`en`, `es`, …) and `does` are required: `cargo plugin check` and `pack` do not let the plugin pass without them, and
`cargo plugin dev` says what to write. Write what a player cares about, such as what the plugin sends and where it goes. Each is
one line without addresses: the reason has up to 120 letters, and `does` up to 300. The other
[permissions](limits.md#permissions) go in the table `[package.metadata.plugin.permissions]`; if you had written them as a
list, `permissions = ["chat"]` is `chat = true` there.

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

## A whole request

`Web.request` sends any method, with a query, headers and a body, and hears the whole answer, also when the page says no:

```rust
Web.request(&Request::patch("https://example.com/notes/7").query("draft", "true").json(&("Hi", 3)).tag("note 7"));
```

The answer arrives in `web_reply`, with its number, its body and the headers you may read: `content-type`, `retry-after`,
`x-ratelimit-…`, `etag`, `last-modified` and `location`. `reply.tag` tells answers apart:

```rust
#[plugin]
struct Notes;

#[events]
impl Events for Notes {
    fn web_reply(&mut self, reply: &WebReply) {
        if reply.is_fine() {
            Chat.notice(format!("{} saved", reply.tag));
        } else if let Some(wait) = reply.header("Retry-After") {
            Chat.notice(format!("The page asks to wait {wait} seconds"));
        } else {
            Chat.notice(reply.failure.clone().unwrap_or_else(|| reply.text()));
        }
    }
}
```

`status` is 0 when nothing answered, and `failure` says why.

`Web.ask` reads and `Web.send` sends: they are `GET` and `POST`, the two methods every plugin with `hosts` has. Any other one,
and any header a page needs from you, are listed in the section of `web`:

```toml
[package.metadata.plugin.permissions.web]
hosts = ["example.com"]
methods = ["GET", "POST", "PATCH", "DELETE"]
headers = ["Authorization"]
en = "To keep a copy of your private chats in your own notes"
does = { en = "Makes a note for each person you whisper with and adds each message to it" }
```

- `methods`: of `GET`, `POST`, `PUT`, `PATCH` and `DELETE`. When you write them, the plugin has those and no others.
- `headers`: the headers your requests write besides `Accept`, `User-Agent`, `If-None-Match` and `If-Modified-Since`,
  which go always. The body says its own `Content-Type`. `Host`, `Cookie`, `Origin`, `Referer`,
  `Content-Length`, `Connection`, `Proxy-…`, `X-Forwarded-…` and the rest that change where or how a request travels never go,
  listed or not.

A request to another host, with another method or with another header does not leave: `web_reply` arrives with `status` 0 and a
`failure` that says what to write in `Cargo.toml` (`web_page` with `Answer::Failed`, for `Web.ask` and `Web.send`). In a test
it fails on its line, and `cargo plugin check` finds it in the code.

```rust
Web.request(&Request::delete("https://example.com/notes/7").header("Authorization", "Bearer …"));
```

In a test, `client.page_replies(address, reply)` and `client.page_replies_json(address, 429, "{}")` answer it.

## What the player reads

Before installing, and in the page of the plugin under **On the internet**, the player reads the words of the client first and
yours after them:

| Your section has | The player reads |
|---|---|
| `hosts` | Connect to the internet, only to: example.com |
| any method | · Read pages of these sites and send them what it can see, such as what is said in the room |
| `POST`, `PUT` or `PATCH` | · Create and change things on these sites |
| `DELETE` | · Delete things on these sites |
| `headers` | · Sign in to these sites with a key, token or password you give it, in red |
| the reason | The author says: … |
| `does` | What it does there, in the author's words: … |

When the plugin signs in, the question before installing begins with this block. An update that adds a host, a method or a
header asks the player again, and what is new says so. A new host shows the whole block again, with every host, since the
key and everything else the plugin does go there too. In [developer mode](trying.md) the page of an installed plugin also
counts its requests since the client opened, the hosts they went to and when the last one left, and how many were refused;
the log says why.

## Keeping a token

A key the player gives your plugin, such as the token of a bot, is kept in one of its [files](settings.md#files), never in a
setting: the settings are exported with the plugin. Draw its field with `.password()`, so that nobody reads it on the screen:

```rust
#[plugin]
struct Bot {
    #[skip]
    token: String,
}

#[events]
impl Events for Bot {
    fn started(&mut self, _: &Started) {
        self.token = Storage.load("token.json").unwrap_or_default();
    }
}

#[actions]
impl Bot {
    #[window("Bot", width = 260)]
    fn panel(&mut self, ui: &mut Ui) {
        if ui.input("Token", &mut self.token).password().changed() {
            Storage.save("token.json", &self.token);
        }
    }

    /// Says who the bot is.
    #[command("who")]
    fn who(&mut self) {
        let header = format!("Bearer {}", self.token);
        Web.request(&Request::get("https://example.com/me").header("Authorization", header));
    }
}
```

## What is allowed

- Only `https`, and only the hosts you wrote. `example.com` does not include `www.example.com`: write both. When one is
  missing, `cargo plugin check` says which one to add, and so does the terminal when the plugin asks for it.
- Only the methods and headers you wrote, as above.
- Not the computer of the player, nor what is at home with it: `localhost`, `127.0.0.1` or `192.168.1.1` never answer, although
  you write them in `hosts`. To talk with a program of yours, put it on a page of the internet.
- In the Chrome version, only the pages that let other sites read them (with CORS), because the browser decides it. What works in
  the native client may fail there with an answer that did not arrive. `Web.request` works there as well; a page also has to
  allow its method and its headers, such as `Authorization`, and a reply only has the headers the page lets other sites read.
- Four pages at the same time. An answer can have 2 MB, and what you send 256 KB.
- The page knows nothing about the player unless you tell it, and the player reads in `does` what you tell it.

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
