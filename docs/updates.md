# Updates of the client

The native client can look for a newer release, download it and replace itself. The user decides every step and can
change every decision in Settings, Updates. The browser build has none of this.

## What the owner has to do once

Until these steps are done the client only looks for releases and links to their web page, and the release workflow
stops when it signs the packages.

1. Install [minisign](https://jedisct1.github.io/minisign/) on your own computer.
2. Create an Ed25519 key pair with a password: `minisign -G -E -p update.pub -s update.key` (with minisign 0.12 or
   older leave out `-E`, Ed25519 is its only kind). The release workflow installs Ubuntu's minisign, which may not read
   the newer SLH-DSA keys.
3. Keep `update.key` and its password somewhere safe outside the repository, with a copy. Never commit them. Whoever
   has them can sign an update that every client accepts; if they are lost, installed clients can no longer update
   themselves and their users have to download a release by hand.
4. In GitHub, Settings, Secrets and variables, Actions, create two repository secrets: `UPDATE_SIGNING_KEY` with the
   whole content of `update.key` (both lines) and `UPDATE_SIGNING_PASSWORD` with its password.
5. Copy the second line of `update.pub` (it starts with `RW`) into `UPDATE_PUBLIC_KEY` in
   `crates/client/src/modules/client_update/source.rs` and commit it.
6. Publish a release as always. The workflow signs every package, checks each signature against
   `UPDATE_PUBLIC_KEY` and publishes the `.minisig` files beside the packages. Windows and Linux go out as soon as
   they are built; the macOS and the 32-bit Windows packages are added to the same release when they are ready (if one failed,
   run the failed jobs again).

The first signed release still has to be downloaded by hand: older clients do not have the key. From that one on,
clients can install the next ones.

To change the key, publish a release signed with the old key whose `UPDATE_PUBLIC_KEY` is the new one, and only then
replace the secrets. Clients that skip that release have to download the next one by hand.

## What a release needs

- a tag `v<major>.<minor>.<patch>`, not a draft or a prerelease;
- packages named `rustbbo-v<version>-<system>.zip` or `.tar.gz` with the executable at their root, and the SHA-256
  GitHub publishes for them;
- on Windows, `windows-x64` and `windows-x86`, the one for 32 bits: each client updates from its own. The one for 32 bits
  draws with Vulkan or OpenGL: DirectX 12 does not work there until wgpu publishes its fix (gfx-rs/wgpu#11071);
- on macOS, both `macos-arm64` and `macos-x64`: the clients update from the one of their processor, also inside
  `Rustbbo.app`. `macos-universal.zip` is the app to download by hand, for any Mac, and no client asks for it;
- `<package>.minisig`, whose trusted comment is the exact name of the package, so that an old package cannot be
  passed off as a new version;
- an executable that answers `--version` with its own version.

## What happens in the client

| Step | Who decides | Default |
|---|---|---|
| look for a new version | at start, only with the button, never | at start |
| download | always ask, automatic | always ask |
| install | always asks | there is no other option |
| keep the previous version | yes, no | yes |

The client looks as soon as it opens, before the login. On the login screen the notice appears over the card, and it goes
away if the player logs in without answering it. When the client opens with a login link or a ticket, the hotel loads
meanwhile, but the client does not connect until it knows whether there is a new version (four seconds at most, counted
from the start) and the player has answered. The login code is not used while it waits: if the player updates then, the
new version receives it, in the environment of its process and never in its arguments, and logs in by itself.

Requests go only to `api.github.com`, `github.com` and GitHub's file hosts, over HTTPS, with the User-Agent
`client-updater` and nothing about the user. The certificates of the system are trusted besides the known ones, as in the rest of the client. "Never" makes no request, stops what is under way and deletes what was
downloaded. For tests, `--var client.update.url=http://127.0.0.1:<port>/latest` reads a local server, with the packages
under `/download/v<version>/`; no other address is accepted and the hotel's variables are not read.

Files, all beside the executable or in the cache folder:

| File | What it is |
|---|---|
| `<cache>/update/` | the downloaded package and its signature, only after both were checked; deleted once installed |
| `<name>.previous.exe` | the version before the last update |
| `<name>.update` | which versions were swapped and whether the new one has started well; also the lock between two open copies |
| `<name>.new.exe`, `<name>.discarded.exe` | only during a swap; what is left of them is deleted at the next start |

Installing checks the signature again, writes the new executable beside the current one, asks it for its version, moves
the current one aside and puts the new one in its place. An antivirus may hold a new executable, so it has 60 seconds to
answer; when it does not, or when the system does not open it, the window says so and offers the web page. A failure at any point puts the current one back. If the
first start of the new version does not last eight seconds with the hotel loaded or end normally, the next start asks whether to go back. If
the new version does not open at all, opening `<name>.previous.exe` asks the same.
