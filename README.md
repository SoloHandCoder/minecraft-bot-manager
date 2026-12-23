# Minecraft Bot Manager

A desktop app for running several Minecraft bots at once. Send them to servers,
watch their chat, health and inventory, give orders in a console, and write scripts in
plain English for jobs such as finding blocks, picking up items or trading with
villagers. A script can run on each bot, or once for all of them.

```sk
on chat:
	if message contains "need wood":
		mine nearest oak log
		collect items within 8 blocks
		go to player
		drop all oak logs
```

Works with **Minecraft Java Edition** servers. 26.4.1 works best, and
[other versions from 1.8 on](docs/getting-started.md#other-minecraft-versions) work too. Only use bots on servers you
own or that allow them.

- [Getting started](docs/getting-started.md)
- [Scripting](docs/scripting.md)

## Get the app

[Download it for Windows, macOS or Linux](https://solohandcoder.github.io/minecraft-bot-manager/download.html).

The installers are made on GitHub:

- **To try a change:** open **Actions**, choose **Build app** and press **Run workflow**.
  The finished run's page has the installers.
- **To publish a version:** raise `version` in `src-tauri/tauri.conf.json` on `main`.
  GitHub then builds the installers, makes the tag and publishes the release, which
  is where the website's download buttons lead.

The app updates itself with files signed by the key in the repository secret
`TAURI_SIGNING_PRIVATE_KEY`. Without that secret the installers are still made, but
the app won't find the update.

To run it from source, install [Rust](https://rustup.rs),
[Node.js](https://nodejs.org) 22 or later, and
[what Tauri needs for your system](https://tauri.app/start/prerequisites/). Then:

```bash
npm install
npm run tauri dev
```

The first build takes several minutes. `npm run tauri build` makes an installer.

## The website

`site/` turns the files in `docs/` into a website. `npm run site` builds it into
`site/dist`.

It is at <https://solohandcoder.github.io/minecraft-bot-manager/> and updates by itself whenever `docs/` or `site/` changes on `main`.

## How it is built

- `core/` is the bot engine, in Rust. It uses
  [Azalea](https://github.com/azalea-rs/azalea) to play the game. The scripting
  language is in `core/src/script/`.
- `src-tauri/` is the desktop app around it.
- `ui/` is what you see in the window, in TypeScript.

Run the tests with `cargo test -p botcore`.

Azalea follows the newest Minecraft version. To move to a newer one, change `rev`
in `core/Cargo.toml` to a later Azalea commit and fix whatever stops compiling.

Bots join other Minecraft versions through
[ViaProxy](https://github.com/ViaVersion/ViaProxy) and its add-on
[OpenAuthMod](https://github.com/ViaVersionAddons/ViaProxyOpenAuthMod), a separate
program under the GPLv3 licence. They aren't part of this app: the app downloads them
from their GitHub pages the first time someone chooses another version.
