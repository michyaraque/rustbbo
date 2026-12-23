# Messages

The client and the hotel talk with messages. The rest of the API is made of them, so you seldom need one. Use them for
what nothing else reaches.

They come with the largest permission there is: a plugin that uses them can read private messages. A player will think
twice before accepting it.

## Listening

Name the messages you want over the event. You are only woken for those:

```rust
#[packets(Incoming::Chat, Incoming::Shout)]
fn packet_in(&mut self, packet: &mut PacketIn) {
    if let Some((index, text)) = packet.read::<(i32, String)>() {
        packet.change((index, text.to_uppercase()));
    }
}
```

`packet_in` is for what arrives and `packet_out` for what the client is about to send. Both can be cancelled.

## Its fields

A message has no names inside, only values in an order. You have to know them. `read` takes the first ones:

```rust
#[packets(Outgoing::Dance)]
fn packet_out(&mut self, packet: &mut PacketOut) {
    let mut fields = packet.fields();
    let Some(dance) = fields.take::<i32>() else { return };
    Chat.notice(format!("Dance {dance}, and {} bytes more", fields.rest().len()));
}
```

- `packet.read::<(i32, String)>()` reads the first fields together.
- `packet.fields()` reads them one by one with `take`.
- `packet.change((…))` writes the first ones again and leaves the rest.
- `packet.write((…))` writes all of them again.

A field is an `i32`, another number, a `bool`, a `String`, or a `Vec` of them.

## Sending and stopping

```rust
Outgoing::LookTo.send((4, 7));
Incoming::PromoArticles.block();
```

`block()` stops a message until `unblock()` or until the plugin stops. It is faster than cancelling it every time.

## What cannot be done

- The messages that sign you in, or that say who you are outside of the hotel, are not in the list.
- Those that spend, sell or give something away can be seen and stopped, but not sent or changed. The
  [list](reference/messages.md) marks them.
- A message can have 16 KB, and there is [a limit for each second](limits.md#limits).
