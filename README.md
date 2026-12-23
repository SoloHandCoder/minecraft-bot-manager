# Minecraft Bot Manager

A desktop app for running several Minecraft bots at once. Send them to servers,
watch their chat, health and inventory, and write scripts in plain English for jobs
such as finding blocks, picking up items or trading with villagers.

```sk
on chat:
	if message contains "need wood":
		mine nearest oak log
		collect items within 8 blocks
		go to player
		drop all oak logs
```

Works with **Minecraft Java Edition 26.4.1** servers. Only use bots on servers you
own or that allow them.

- [Getting started](docs/getting-started.md)
- [Scripting](docs/scripting.md)

## Get the app

Installers for Windows, macOS and Linux are made on GitHub:

- **To try it:** open **Actions**, choose **Build app** and press **Run workflow**.
  The finished run's page has the installers.
- **To publish a version:** set the same version in `src-tauri/tauri.conf.json`, then
  publish a release with a new tag such as `v0.1.0`. The installers are added to it
  when the build finishes, and the website's download buttons lead there.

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

It isn't published while this repository is private. To publish it:

1. Make the repository public.
2. Under **Settings**, **Pages**, set **Source** to **GitHub Actions**.
3. Under **Actions**, choose **Publish website** and press **Run workflow**.

After that it updates by itself whenever `docs/` or `site/` changes on `main`.

## How it is built

- `core/` is the bot engine, in Rust. It uses
  [Azalea](https://github.com/azalea-rs/azalea) to play the game. The scripting
  language is in `core/src/script/`.
- `src-tauri/` is the desktop app around it.
- `ui/` is what you see in the window, in TypeScript.

Run the tests with `cargo test -p botcore`.

Azalea follows the newest Minecraft version. To move to a newer one, change `rev`
in `core/Cargo.toml` to a later Azalea commit and fix whatever stops compiling.
