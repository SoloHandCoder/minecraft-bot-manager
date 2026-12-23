# Scripting guide

Scripts are written in plain English, in the style of
[Skript](https://github.com/SkriptLang/Skript). If you have used Skript before you
will feel at home, but this is a separate language with commands for bots, so
scripts from a server won't run here unchanged.

```sk
on start:
	loop 5 times:
		mine nearest oak log
		if it failed:
			say "I can't find any more trees."
			stop
	say "I have %amount of oak logs% oak logs!"
```

## The basics

- One instruction per line.
- A line that ends with `:` starts a section. The lines that belong to it are
  indented below it, with a tab or with spaces.
- Anything after `#` is a note for people.
- Capital letters don't matter.
- Write blocks, items and mobs by name, singular or plural: `oak log`,
  `oak logs`, `diamond pickaxe`, `zombies`.
- Text goes between quotes. Put values inside it between percent signs:
  `"I have %bot's health% health"`. Write `%%` for a real percent sign and `""`
  for a quote.

The editor points out mistakes and their line as you type.

## When things happen

| Line | Runs |
| --- | --- |
| `on start:` | Once, when you press Run |
| `every 5 seconds:` | At the start, and again 5 seconds after it finishes. Also `ticks`, `minutes` and `hours` |
| `on chat:` | When another player sends a message. Has `event-message` and `event-player` |
| `on player join:` | When someone joins the server. Has `event-player` |
| `on player quit:` | When someone leaves the server. Has `event-player` |
| `on damage:` | When the bot loses health. Has `event-damage` and `attacker` |
| `on death:`, `on respawn:` | When the bot has died, and when it is back |
| `on break of diamond ore:`, `on place:` | When someone breaks or places a block nearby. Has `event-block` |
| `on pickup of diamond:` | When the bot picks something up. Has `event-item` |
| `on spawn of monster:`, `on death of zombie:` | When a mob appears or dies nearby. Has `event-entity` |
| `on player coming within 10 blocks:` | Also `leaving 10 blocks`, and any mob. Has `event-entity` |
| `on private message:`, `on server message:` | Has `event-message` |
| `on health change:`, `on hunger change:` | Has `event-health` or `event-food`, and `event-change` |
| `on weather change:`, `at 18:00:` | |
| `on console message:` | When you type in the app's console. Has `event-message` |
| `on bot connect:`, `on bot disconnect:` | When one of your bots comes or goes. See [Several bots](#several-bots) |

These can also be written without `event-`. Events in the game have `event-world` and
`event-bot` too.
The [documentation](https://solohandcoder.github.io/minecraft-bot-manager/documentation.html)
lists them all, with examples.

`command /name:` runs when a player writes `!name` in chat. See
[Commands](#commands).

Lines outside any event run at the start, so a short script doesn't need
`on start:`.

A script ends when it has nothing left to do, at `stop script`, when you press
**Stop**, or when the bot disconnects. One with `every`, `at` or an event other
than `on start` keeps running.

## If, else and conditions

```sk
if bot's health is less than 10:
	eat bread
else if bot has at least 5 diamonds:
	say "I'm rich!"
else:
	jump
```

Short ones fit on one line: `if bot's food < 15: eat bread`, or
`eat bread if bot's food < 15`. For many conditions, put one on each line below
`if any:` or `if all:`, followed by `then:`.

A condition on a line of its own skips the rest of its section unless it is true.
Directly in an event, that ends the event. In a loop, the next round begins.

```sk
on chat:
	player is "Steve"
	say "Hi Steve, only you get an answer."
```

| Condition | True when |
| --- | --- |
| `{x} is 5`, `{x} is not 5` | They are the same, or not |
| `message is "yes" or "ok"` | It is any of these |
| `{x} is greater than 5`, `less than`, `at least`, `at most` | Also `>`, `<`, `>=`, `<=` |
| `message contains "hello"` | The text, or list, has it |
| `message starts with "bot"`, `ends with` | |
| `{x} is between 1 and 10` | It is one of the two or lies in between |
| `player is in {friends::*}` | The list has it |
| `{x} is set`, `nearest cow exists` | There is one |
| `bot has 5 diamonds` | It carries at least that many |
| `bot has room` | It has an empty slot |
| `bot is holding diamond pickaxe` | |
| `nearest zombie is within 5 blocks` | It is that close to the bot |
| `nearest zombie is alive`, `is dead` | |
| `chance of 25%` | One time in four |
| `it worked`, `it failed` | The last action did, or didn't |

Join conditions with `and` and `or`, and put `not` in front to turn one around.

## Loops

| Line | What it does |
| --- | --- |
| `loop 10 times:` | Repeats. `loop-number` counts from 1 |
| `loop all oak logs within 20 blocks:` | Once for each. `loop-block` is the current one |
| `loop {names::*}:` | Once for each thing in a list |
| `loop integers from 1 to 5:` | Counts |
| `for each {_name} in {names::*}:` | Puts each thing in a variable of your own |
| `while bot has room:` | Repeats as long as the condition is true |
| `do while bot has room:` | The same, but runs at least once |

`loop-value` always works, and `loop-index` is its place in the list. With loops
inside each other, `loop-value-1` is from the outermost and `loop-value-2` from the
next. `exit loop` leaves the loop, `exit 2 loops` leaves two, and `continue` skips to
the next round.

## Variables

```sk
set {home} to bot's position
add 1 to {visits}
remove 1 from {visits}
delete {home}

set {friends::*} to "Steve" and "Alex"
add "Kim" to {friends::*}
set {homes::%bot's name%} to bot's position
```

Variables work as in Skript:

- `{home}` is shared by all scripts and all bots, and is still there after you close
  the app. If each bot needs its own, put its name in: `{homes::%bot's name%}`.
- `{_home}`, with a `_`, belongs only to the event, command or function it is in.
- `{-home}` is shared, but forgotten when the app closes.
- `{friends::*}` is a list. `{friends::1}` is one thing in it.

Because `{friends::*}` is kept, `add` in `on start:` would make it longer each time.
Use `set`, or give it a value only if it has none yet:

```sk
variables:
	{visits} = 0

on start:
	add 1 to {visits}
```

Players and bots are kept as their name, and items as their kind and amount, without
enchantments or wear. Mobs and dropped items are forgotten when the app
closes; everything else is kept. If the file with the variables is ever damaged, the
app keeps a copy next to it, starts with empty variables and says so in the bot's
activity.

There is much more for lists, such as `sorted {n::*}`, `first element of {n::*}`,
`join {n::*} with ", "` and `{n::*} where [input is greater than 5]`.

To put settings at the top, use options. They are filled in before the script runs:

```sk
options:
	block: diamond ore

on start:
	mine nearest {@block}
```

## Actions

The bot does one action at a time and waits until it is done. If one can't be done
the reason goes to the bot's activity and the script carries on. Check for it with
`if it failed:`; `failure reason` is the reason.

### Moving

| Line | What it does |
| --- | --- |
| `go to 100, 64, -20` | Walks there |
| `go to nearest player` | Walks to a block, mob or player |
| `go to {home} stopping 3 blocks away` | |
| `go to {home} digging` | May break blocks on the way |
| `go to {home} for up to 30 seconds` | Gives up after 2 minutes unless you say otherwise |
| `follow nearest player` | Until the script stops. Add `for 5 minutes` or `staying 5 blocks away` |
| `look at nearest player` | |
| `jump` | |
| `stop moving` | |

### Blocks and mobs

The bot walks up to things by itself.

| Line | What it does |
| --- | --- |
| `mine nearest diamond ore` | Breaks it with the best tool in the hotbar |
| `mine block below bot` | Also `block above`, and `block at 1, 2, 3` |
| `use nearest lever` | Right-clicks a block or mob |
| `attack nearest monster within 8 blocks` | Hits it once |
| `kill nearest zombie` | Hits it until it is dead |
| `shoot nearest skeleton` | One arrow from a bow |
| `place torch on block below bot` | Also `at`, `below` and `against` |
| `fill 0, 64, 0 to 5, 65, 0 with cobblestone` | Up to 512 blocks |
| `use bone meal on nearest wheat` | Any item on any block or mob |
| `harvest all wheat within 20 blocks and replant` | Only what is fully grown |
| `open nearest oak door`, `close nearest oak door`, `turn on nearest lever` | Only if it isn't already |
| `sleep`, `wake up` | In the nearest bed |
| `feed all cows within 10 blocks`, `shear nearest sheep`, `milk nearest cow` | |
| `tame nearest wolf`, `ride nearest horse`, `dismount` | |

### Talking

| Line | What it does |
| --- | --- |
| `say "hello"` | Chats |
| `send "hello" to "Steve"` | Sends a private message, using `/msg` |
| `run command "/home"` | |
| `print "hello"` | Writes to the bot's activity, which only you see |

### Items

| Line | What it does |
| --- | --- |
| `collect items within 16 blocks` | Walks to dropped items to pick them up |
| `hold diamond pickaxe` | Also `hold best weapon` and `hold best tool for stone` |
| `wear best armour`, `wear iron helmet`, `take off everything` | |
| `hold shield in off hand`, `swap hands` | |
| `select slot 0`, `move slot 20 to slot 1`, `drop slot 5` | Slots 0 to 8 are the hotbar |
| `craft 4 sticks`, `smelt all raw iron` | Uses a crafting table or furnace within 32 blocks |
| `eat bread` | Holds it and eats. `drink` works too |
| `use held item` | Right-clicks with it |
| `drop 5 dirt`, `drop all dirt`, `drop everything` | |
| `open nearest chest` | Also barrels and other containers |
| `take 10 iron ingots from chest` | From the open chest. Also `take all …` and `take everything` |
| `put all cobblestone in chest` | |
| `close chest` | |

### Villagers

| Line | What it does |
| --- | --- |
| `buy 5 bookshelves from nearest librarian` | Trades until it has that many more |
| `buy 5 bread from nearest farmer for at most 2 emeralds` | Only if one trade costs no more than that |
| `sell all wheat to nearest farmer` | Until it runs out, or the villager stops buying |

```sk
set {_villager} to nearest librarian
loop trades of {_villager}:
	print "%loop-trade%, %loop-trade's stock% left"
```

A trade also has a `result` and a `price`.

### Waiting and stopping

| Line | What it does |
| --- | --- |
| `wait 2 seconds` | |
| `wait until bot's health is 20 for up to 1 minute` | Leave out `for up to` to wait as long as it takes |
| `stop` | Ends this event |
| `stop script` | Ends everything |

## Values

Bots only see the part of the world the server has sent them.

| Value | What it is |
| --- | --- |
| `nearest oak log` | The nearest block or mob of a kind. Looks 64 blocks away; add `within 20 blocks` to change that |
| `all cows within 30 blocks` | A list, nearest first |
| `nearest player`, `nearest monster`, `nearest villager`, `nearest farmer` | |
| `players in radius 10 of bot`, `ores within 20 blocks of {home}` | A list of what is around a place |
| `nearest 3 cows`, `2nd nearest chest`, `furthest player` | |
| `visible players`, `exposed ores in radius 20` | In plain view, or touching air |
| `all players where [input's health < 10]`, `nearest player except "Steve"` | Leaves out the rest |
| `locations of all players`, `all cows sorted by health` | |
| `nearest dropped item`, `nearest dropped diamond` | |
| `player named "Steve"` | A player the bot can see |
| `bot's health`, `food`, `level`, `name`, `position`, `inventory`, `held item` | |
| `nearest cow's health`, `position`, `x`, `y`, `z`, `name`, `type` | |
| `nearest villager's job` | |
| `amount of diamonds` | How many the bot carries |
| `amount of diamonds in chest`, `items in chest` | In the open chest |
| `size of {list::*}` | |
| `block at 1, 2, 3`, `block below bot` | |
| `distance to nearest cow`, `distance between {a} and {b}` | In blocks |
| `random integer between 1 and 6`, `random element of {list::*}` | |
| `uppercase of message`, `lowercase of message`, `length of message` | |
| `words of message`, `argument 2 of message` | Split at spaces |
| `split message at ","` | A list |
| `message parsed as integer` | Also `number`, `boolean`, `time span`, `player`, `item`, `block` and more. Not set if it isn't one |
| `first 3 characters of message`, `characters 2 to 5 of message` | |
| `now`, `time since {seen}`, `5 minutes ago` | |
| `{x} otherwise 5` | `5` if `{x}` isn't set |
| `"yes" if {x} is 1 else "no"` | |

Name a whole group with `any`: `any log`, `any ore`, `any food`, `any sword`.

An item knows its `durability`, `enchantments`, `custom name`, `lore` and `slot`, as in
`durability of bot's held item`. Mobs and players know their `helmet`, `held item`,
`custom name` and `owner`. Check them with `is a baby`, `is tamed`, `is on fire`,
`is wearing any helmet` and more.

Sums use `+`, `-`, `*`, `/` and `^`, with brackets. There are also `round(x)`,
`floor(x)`, `ceil(x)`, `abs(x)`, `sqrt(x)`, `min(a, b)`, `max(a, b)`, `mod(a, b)` and
`location(x, y, z)`. The [documentation](https://solohandcoder.github.io/minecraft-bot-manager/documentation.html)
has the rest, such as `sin(x)`, `sum({n::*})` and `clamp(x, 1, 64)`.

## Functions

Give a name to lines you use more than once:

```sk
function store(item):
	open nearest chest
	put all {_item} in chest
	close chest

function double(n):
	return {_n} * 2

on start:
	store("cobblestone")
	print double(4)
```

Values can have a type and a default: `function store(item: item, count: number = 64):`. So can what comes back: `function double(n: number) :: number:`.

All your scripts can use a function, so you can keep the ones you like in a script of their own. Write `local function` for one that only its own script can use.
A plural type, such as `items`, takes a list.

## Commands

```sk
command /give <amount: integer> <what: item>:
	usage: !give 5 dirt
	trigger:
		go to event-player
		drop {_amount} of {_what}
```

Players call it by writing `!give 5 dirt` in chat, as Minecraft wouldn't send the bot
a message that starts with `/`. `arg-1` and `arg-2` work too. Put `[` and `]` around
an argument that can be left out. Someone who gets it wrong is told the usage.

From the app's console, `!give 5 dirt` works as well. There is no `event-player` then,
and what is wrong is written to the console.

## Several bots

On the **Scripts** page you choose how each script runs:

- **On every bot** (the usual way): every bot gets its own copy, and `bot` is the one it
  runs for.
- **Once, for all bots**: there is one copy. It hears the events of every bot, and
  in an event `bot` is the bot it happened to. Everywhere else, say which one you mean.

```sk
on start:
	set {miner} to bot named "Miner"
	make {miner} hold best tool for stone
	as {miner}:
		mine nearest stone
		say "I got some"

on chat:
	if event-message is "come here":
		go to event-player
		print "%event-bot% is on its way"
```

| Line | What it does |
| --- | --- |
| `bot named "Miner"` | One of your bots that is online |
| `all bots` | All that are online, also for `loop all bots:` |
| `event-bot`, `this bot` | The one it happened to, and the one the lines run as |
| `as {miner}:` | The lines below run as that bot. Several take turns |
| `make all bots jump` | One action. Several do it at the same time |
| `{miner}'s health` | Also `position`, `food`, `held item` and the rest |

These work in scripts for each bot too, so one bot can call another.

## The console

What you type in the app's **Console** reaches scripts with `on console message:`,
unless it is one of the console's own commands. Type `help` to see those.

```sk
on console message:
	if first word of event-message is "dig":
		set {_amount} to 2nd word of event-message parsed as integer
		loop {_amount} times:
			mine nearest stone
```

## Scripts from other people

Scripts can't reach your files, other programs or other websites. They can still
make a bot chat, drop its items and run commands it has permission for, so read a
script before you run it.
