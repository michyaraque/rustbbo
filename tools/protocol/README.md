# Protocol sync

This Rust tool turns the official classic client release into our own protocol files. It does not read files from another
project and does not connect to a game server.

## How it works

1. Every supported hotel's public `gamedata/clienturls` is read. Its `html-windows` or `html-osx` manifest gives the
   current `releaseId`; `html-windows-version` and `html-osx-version` are the fallback.
2. When a release needs a protocol file, the matching official client bundle is downloaded from
   `images.habbo.com/habbo-clients/classic-js/prod/<releaseId>/habbo-air/HabboAirLauncher.browser.js` and cached under
   `cache/protocol`.
3. The client bundle is parsed with Oxc. The tool extracts the `HabboMessages` table (`this.events[id]` and
   `this.composers[id]`), the hello message, the RSA modulus and the WebSocket subprotocol.
4. Message names come from the previous protocol file. The table order is stable across releases, so unchanged
   message classes are matched first by a normalized syntax signature (names are alpha-renamed, so obfuscated and
   readable identifiers do not matter), then by a signature that keeps readable names for count mismatches, and finally
   by an order-preserving similarity pass for small structural changes.
5. If a message cannot be matched safely, the run fails and writes no protocol file. Messages that are new in the
   client are listed as unnamed and are left out until we add them.

The hello composer is matched by its containing the release id, so its changing release string does not break the
match.

## Protocol file

```json
{
 "format": 2,
 "release": { "major": 145, "build": "145_classic-js-…" },
 "handshake": {
  "subprotocol": "…",
  "client_type": "FLASH34",
  "capabilities": ["avatar_collectibles", "…"],
  "rsa_modulus": ["C5DFF029…", "…"]
 },
 "incoming": { "AcceptFriendResult": 1971 },
 "outgoing": { "AcceptFriend": 137 }
}
```

`handshake` holds everything sent before encryption: the WebSocket subprotocol, the hello's client type and
capabilities (only non-empty strings, as the client sends them) and the RSA modulus in 64-character lines. Message names
are stored short, without the `MessageEvent`, `MessageComposer`, `Event` or `Composer` suffix and without the brand.
Every field is required, unknown fields are rejected, and an id named twice in one direction fails the run. The layout
is the one read by `crates/proto/src/protocol.rs`; the tests check that every committed file is in this canonical
form.

## Run

Rust stable is required. The tool is the `protocol-sync` workspace package at `tools/protocol`.

```sh
cargo test --locked -p protocol-sync
cargo run --locked -p protocol-sync --
```

The default run uses every supported hotel, including the sandbox. Useful options:

```sh
cargo run --locked -p protocol-sync -- --hotels es
cargo run --locked -p protocol-sync -- --force
```

`--out` and `--cache` override `crates/proto/protocols` and `cache/protocol`. The scheduled GitHub workflow runs the
same command every four hours and commits new or changed files under `crates/proto/protocols`. A hotel release that is
already current is skipped, so no client is downloaded on a quiet run.

## Overrides

A failed run lists the unresolved messages and the anonymous entries with their ids and client class names. Resolve
them in `crates/proto/protocols/overrides.json`, keyed by the full release id:

```json
{
 "146_classic-js-example": {
  "incoming": {
   "SomeExisting": 1234,
   "SomeNew": 4321,
   "SomeRemoved": null
  },
  "outgoing": {
   "Some": 99
  }
 }
}
```

Names are written short, as in the protocol file.

A number maps the name to that id in the target release. `null` drops an old name whose message no longer exists.
Overrides are applied after automatic matching; assigning the same id to two names is an error. The sync regenerates
a release when it has an override section, so editing this file is enough to refresh an already generated protocol.
Once the generated protocol is committed, the names live in that protocol file; the override section can be removed so
later runs skip that release again. New messages should get their real names here before our client code starts using
them.

## Files

- `crates/proto/protocols/<major>.json`: protocol files, one per wire protocol major.
- `crates/proto/protocols/versions.json`: current major per hotel and the protocol files that exist.
- `crates/proto/protocols/overrides.json`: optional manual name fixes.
