# Getting started

## What you need

- A **Minecraft Java Edition** server that you own, or that allows bots. Version
  26.4.1 works best, and [other versions](#other-minecraft-versions) work too.
  Many public servers ban bots and the accounts used for them. Bedrock servers and
  other versions don't work.
- For most servers, a Microsoft account with Minecraft for each bot that is online
  at the same time. A server with `online-mode=false` only needs a username.

## Add a bot

1. If your server needs Microsoft accounts, press **Sign in with Microsoft** on the
   **Bots** page. You get a code to enter on Microsoft's website.
2. Press **Add bot**, and enter a name and the server's address.
3. Choose the account, or "Username only" for a server with `online-mode=false`.
4. Press **Connect**. The bot's own page shows its health, inventory and the chat.

The buttons above the list are for all bots. Tick some of them to use the buttons for
just those.

## Run a script

Choose a script on the bot's page and press **Run**. These come with the app:

| Script | What it does |
| --- | --- |
| Find a block | Finds diamond ore and mines it |
| Collect items | Picks up items that lie around |
| Follow a player | Follows the nearest player |
| Trade with a villager | Sells wheat to a farmer and buys bread |
| Guard | Fights monsters and eats when hungry |
| Chat commands | Lets players you choose give orders in chat |

Open **Scripts** to change them or write your own. There you also choose if a script
runs on every bot or once for all of them, and if it starts by itself.
[Scripting](scripting.md) explains everything a script can do.

## Use the console

**Console** shows what all your bots do, and you can type in it:

| Line | What it does |
| --- | --- |
| `connect`, `disconnect` | Every bot, or the one chosen above |
| `run Guard`, `stop Guard`, `stop` | Starts a script, stops it, or stops all |
| `say hello`, `/home` | Chats or runs a command as the bot |
| `bots`, `scripts`, `help` | Lists them |

Anything else goes to your scripts, to `on console message:`.

## Updates

The app looks for a new version when it opens and installs it, unless a bot is online.
You can turn that off, or look for one yourself, in **Settings**. Version 0.1.2 and
older can't do this: download the newest version once by hand.

## If something goes wrong

**The bot can't connect.** Check that you can join the same address yourself, and
that the Minecraft version in Settings is the one the server runs.

**It gets kicked straight away.** The reason is on the bot's page. If the server has
a whitelist, add the bot to it. If it says the username couldn't be verified, the
server needs a Microsoft account.

**Windows or macOS warns about the app.** The installers aren't signed. On Windows,
choose **More info**, then **Run anyway**. On macOS, open **System Settings**,
**Privacy & Security**, and choose **Open Anyway**.

**A script does nothing.** Look at the bot's activity: when an action can't be done,
the line and the reason are there.

## Your data

Bots, scripts and accounts are files in the app's data folder, on your computer:

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\com.solohandcoder.minecraft-bot-manager` |
| macOS | `~/Library/Application Support/com.solohandcoder.minecraft-bot-manager` |
| Linux | `~/.local/share/com.solohandcoder.minecraft-bot-manager` |

`accounts.json` holds Microsoft sign-in tokens, unencrypted. Never share that file:
anyone who has it can use those accounts.

## Other Minecraft versions

Bots speak Minecraft 26.4.1. For a server with another version, from 1.8 up, choose
it under **Settings > Minecraft version**. Not sure which one it is? Choose **Same as
the server**. You can also give one bot its own version when you add or edit it.

This needs **Java 17 or newer** on your computer. You can get it from
[adoptium.net](https://adoptium.net).

The first time, the app downloads [ViaProxy](https://github.com/ViaVersion/ViaProxy)
(53 MB) and its add-on
[OpenAuthMod](https://github.com/ViaVersionAddons/ViaProxyOpenAuthMod). ViaProxy is a
separate program that translates between Minecraft versions. After that, a bot needs a
few seconds longer to join.

Bots with a Microsoft account work too. ViaProxy runs on your own computer and never
gets the account: the app itself tells Mojang that the bot is joining.

Things that don't exist in the older version, such as newer blocks, don't work there.
On servers before 1.17, moving items, trading and crafting take a bit longer.
