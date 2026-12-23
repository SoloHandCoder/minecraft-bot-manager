# Built in

The syntax that comes with the app.

## On start

Type: Event
Since: 0.1.1

```pattern
on (start|script start|run|load):
```

Runs once, when you press Run. Lines outside any event run at the start too.

Values:

- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Say hello

```sk
on start:
	say "Hello, I am %bot's name%"
```

### Remember where it started

```sk
on start:
	set {home} to bot's position

every 10 minutes:
	go to {home}
```

### Without the event

```sk
print "This line also runs at the start"
```

## On chat

Type: Event
Since: 0.1.1

```pattern
on (chat|chat message|message):
```

Runs when another player sends a message. The bot doesn't react to its own messages or to announcements from the server.

Values:

- `event-player`: the name of the player who sent it. You can go to them, follow them or look at them. Also `player`
- `event-message`: what they said, as text. Also `message`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Come when called

```sk
on chat:
	if event-message contains "come":
		go to event-player
```

### Only listen to one player

```sk
on chat:
	event-player is "Steve"
	if event-message is "drop everything":
		drop everything
	else if event-message is "stop":
		stop script
```

### Answer a question

```sk
on chat:
	if event-message is "how are you" or "you ok?":
		send "I have %bot's health% health" to event-player
```

### Count messages

```sk
on chat:
	add 1 to {messages::%event-player%}
	print "%event-player% has sent %{messages::%event-player%}% messages"
```

## On player join

Type: Event
Since: 0.1.1

```pattern
on [player] join:
```

Runs when someone joins the server.

Values:

- `event-player`: the name of the player who joined. Also `player`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Welcome them

```sk
on player join:
	say "Welcome, %event-player%!"
```

### Greet regulars differently

```sk
on join:
	if {seen::%event-player%} is set:
		say "Welcome back, %event-player%"
	else:
		say "Nice to meet you, %event-player%"
	set {seen::%event-player%} to true
```

## On player quit

Type: Event
Since: 0.1.1

```pattern
on [player] (quit|leave):
```

Runs when someone leaves the server.

Values:

- `event-player`: the name of the player who left. Also `player`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Write it down

```sk
on player quit:
	print "%event-player% left"
```

### Stop when the owner leaves

```sk
on quit:
	if event-player is "Steve":
		stop script
```

## On damage

Type: Event
Since: 0.1.1

```pattern
on [bot] damage:
```

Runs when the bot loses health.

Values:

- `event-damage`: how much health it lost, as a number. Two is one heart. Also `damage`
- `event-attacker`: the mob or player who did it, if any. Also `attacker`
- `event-cause`: how it happened, such as `mob attack`, `fall` or `lava`. Also `damage cause`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Shout

```sk
on damage:
	say "Ouch! That took %event-damage% health."
```

### Run home when hurt

```sk
on start:
	set {home} to bot's position

on damage:
	if bot's health is less than 8:
		stop moving
		go to {home}
```

### Hit back

```sk
on damage:
	if attacker is set:
		attack attacker
```

## On death

Type: Event
Since: 0.1.1

```pattern
on [bot] death:
```

Runs when the bot has died. The bot respawns by itself, see On respawn.

Values:

- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Go back to work

```sk
on death:
	wait 2 seconds
	go to 100, 64, -20
```

### Count deaths

```sk
on death:
	add 1 to {deaths}
	say "That was death number %{deaths}%"
```

## Every

Type: Event
Since: 0.1.1

```pattern
every [%number%] (tick|second|minute|hour)[s]:
```

Runs at the start, then again and again. The wait begins when the lines inside are done.

Values:

- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Guard

```sk
every 5 ticks:
	attack nearest monster within 8 blocks
```

### Announce the time left

```sk
on start:
	set {left} to 10

every 1 minute:
	say "%{left}% minutes to go"
	remove 1 from {left}
	if {left} is 0:
		stop script
```

### Eat when hungry

```sk
every 10 seconds:
	if bot's food is less than 14:
		eat bread
```

## Is

Type: Condition
Since: 0.1.1

```pattern
%value% (is|are|=) [equal to] %value% [or %value%]
%value% (is not|isn't|are not|aren't|!=) %value% [or %value%]
```

Compares two things. Give several choices with `or`. Capital letters don't matter.

### One of several

```sk
on chat:
	if event-message is "yes" or "ok" or "sure":
		say "Great!"
```

### A kind of block

```sk
if block below bot is not grass block:
	print "I'm not standing on grass"
```

### Numbers

```sk
if {count} = 5:
	print "Five"
```

## Is greater or less than

Type: Condition
Since: 0.1.1

```pattern
%number% is (greater|more) than %number%
%number% is (less|smaller) than %number%
%number% is (at least|at most) %number%
%number% (>|<|>=|<=) %number%
```

Compares numbers. Never true if one of them isn't set.

### Check health

```sk
if bot's health is less than 10:
	say "I need help!"
```

### With signs

```sk
if amount of cobblestone >= 64:
	drop 64 cobblestone
```

### Not too far

```sk
if distance to nearest player is at most 5:
	say "You're close"
```

## Contains

Type: Condition
Since: 0.1.1

```pattern
%text/list% (contains|contain) %value%
%text/list% (does not contain|doesn't contain|don't contain) %value%
```

True if a text has another text in it, or a list has a thing in it.

### A word in a message

```sk
on chat:
	if event-message contains "hello":
		say "Hi %event-player%"
```

### A list of allowed players

```sk
on start:
	add "Steve" and "Alex" to {friends::*}

on chat:
	{friends::*} contains event-player
	say "Yes, friend?"
```

## Is set

Type: Condition
Since: 0.1.1

```pattern
%value% is [not] set
%value% (exists|exist)
%value% (doesn't exist|does not exist)
%list% is [not] empty
```

True if there is something there.

### Before using a variable

```sk
if {home} is set:
	go to {home}
else:
	print "I don't know where home is"
```

### Is there one nearby

```sk
if nearest cow within 20 blocks exists:
	go to nearest cow
```

### An empty list

```sk
if {jobs::*} is empty:
	stop script
```

## Has item

Type: Condition
Since: 0.1.1

```pattern
bot has [at least|any] [%number%] %item%
bot (doesn't have|does not have|has no) %item%
```

True if the bot carries at least that many.

### Enough to trade

```sk
if bot has at least 20 wheat:
	sell all wheat to nearest farmer
```

### Out of food

```sk
if bot doesn't have bread:
	say "Could someone bring me bread?"
```

## Has room

Type: Condition
Since: 0.1.1

```pattern
bot (has|doesn't have) [any] (room|space)
```

True if the bot has an empty inventory slot.

### Mine until full

```sk
while bot has room:
	mine nearest stone
	if it failed:
		exit loop
	collect items within 6 blocks
```

### Empty it

```sk
if bot doesn't have room:
	open nearest chest
	put everything in chest
	close chest
```

## Is holding

Type: Condition
Since: 0.1.1

```pattern
%entity% is [not] holding %item% [in off hand]
```

True if that item is in the hand of the bot, a mob or a player.

### Hold a sword

```sk
if bot is not holding diamond sword:
	hold diamond sword
```

### Ready to dig

```sk
if bot is holding iron pickaxe:
	mine nearest iron ore
```

## Is within

Type: Condition
Since: 0.1.1

```pattern
%place% is [not] within %number% [blocks] [of %place%]
```

True if something is that close to the bot, or to the place you give.

### Monster warning

```sk
if nearest monster is within 10 blocks:
	say "Watch out!"
```

### Stay near home

```sk
on start:
	set {home} to bot's position

every 5 seconds:
	if bot is not within 30 blocks of {home}:
		go to {home}
```

## Is alive

Type: Condition
Since: 0.1.1

```pattern
%entity% is [not] (alive|dead)
```

True if a mob or player is still there and has health left.

### Fight to the end

```sk
set {_zombie} to nearest zombie
while {_zombie} is alive:
	attack {_zombie}
```

### Say when it is over

```sk
set {_target} to nearest monster
attack {_target}
if {_target} is dead:
	say "Got it in one hit"
```

## Chance

Type: Condition
Since: 0.1.1

```pattern
chance of %number%\%
```

True that often, at random.

### Sometimes jump

```sk
every 5 seconds:
	if chance of 25%:
		jump
```

### Flip a coin

```sk
on chat:
	if event-message is "flip":
		if chance of 50%:
			say "Heads"
		else:
			say "Tails"
```

## It worked

Type: Condition
Since: 0.1.1

```pattern
(it|that) worked
(it|that) (failed|didn't work)
```

Tells you if the last action could be done.

### Try somewhere else

```sk
go to 100, 64, 100
if it failed:
	go to 0, 64, 0
```

### Say why

```sk
open nearest chest
if it failed:
	say "No luck: %failure reason%"
```

## And, or, not

Type: Condition
Since: 0.1.1

```pattern
%condition% and %condition%
%condition% or %condition%
not %condition%
```

Joins conditions or turns one around. Use brackets to group them.

### Both

```sk
if bot has bread and bot's food is less than 15:
	eat bread
```

### Either

```sk
if bot's health < 6 or bot's food < 4:
	say "I'm in trouble"
```

### Grouped

```sk
if not (bot has bread or bot has cooked beef):
	say "I have no food"
```

## Go to

Type: Effect
Since: 0.1.1

```pattern
(go|walk|move) (to|towards) %place%
... stopping %number% [blocks] away
... digging
... for (up to|at most) %time%
```

Walks to a place, block, mob or player. Gives up after 2 minutes unless you say otherwise. With `digging` it may break blocks on the way.

### To coordinates

```sk
go to 100, 64, -20
```

### To a player

```sk
go to nearest player stopping 3 blocks away
```

### Through walls

```sk
go to {home} digging for up to 30 seconds
if it failed:
	say "I can't get home"
```

## Follow

Type: Effect
Since: 0.1.1

```pattern
follow %entity% [staying %number% [blocks] away] [for %time%]
```

Keeps following a mob or player. The script waits here until the time is up, or carries on if it loses sight of them for 10 seconds.

### A player by name

```sk
follow "Steve"
```

### When asked

```sk
on chat:
	if event-message is "follow me":
		follow event-player staying 2 blocks away for 5 minutes
```

## Stop moving

Type: Effect
Since: 0.1.1

```pattern
stop (moving|walking|following|digging|mining)
```

Ends any walking, following or digging, also when another event started it.

### Stay

```sk
on chat:
	if event-message is "follow me":
		follow event-player
	else if event-message is "stay":
		stop moving
```

### Stop when hurt

```sk
on damage:
	stop moving
	say "What was that?"
```

## Look at

Type: Effect
Since: 0.1.1

```pattern
(look|face) [at] %place%
```

Turns to face something.

### A player

```sk
look at nearest player
```

### Watch someone

```sk
every 5 ticks:
	look at nearest player within 10 blocks
```

## Jump

Type: Effect
Since: 0.1.1

```pattern
jump
```

Jumps once.

### Say hi

```sk
on player join:
	jump
	wait 10 ticks
	jump
```

### Keep jumping

```sk
loop 10 times:
	jump
	wait 1 second
```

## Mine

Type: Effect
Since: 0.1.1

```pattern
(mine|break|dig) %block%
```

Walks to a block and breaks it with the best tool in the hotbar. Give it a list to break several.

### The nearest ore

```sk
mine nearest diamond ore
```

### A whole area

```sk
loop all oak logs within 10 blocks:
	mine loop-block
collect items within 12 blocks
```

### Straight down

```sk
loop 3 times:
	mine block below bot
	wait 10 ticks
```

## Use

Type: Effect
Since: 0.1.1

```pattern
(use|click|right click|interact) [on|with] %block/entity%
```

Walks to a block or mob and right-clicks it.

### Pull a lever

```sk
use nearest lever
```

### Open a door for a moment

```sk
use nearest oak door
wait 3 seconds
use nearest oak door
```

### At a place

```sk
right click block at 10, 64, 5
```

## Use held item

Type: Effect
Since: 0.1.1

```pattern
use (held item|item in hand)
```

Right-clicks with what the bot is holding.

### Throw a snowball

```sk
hold snowball
look at nearest player
use held item
```

### Cast a fishing rod

```sk
hold fishing rod
use held item
```

## Attack

Type: Effect
Since: 0.1.1

```pattern
(attack|hit) %entity%
```

Walks to a mob or player and hits it once, when the weapon is ready.

### Until it is gone

```sk
hold iron sword
while nearest zombie within 16 blocks exists:
	attack nearest zombie
```

### Not creepers

```sk
every 5 ticks:
	set {_monster} to nearest monster within 8 blocks
	if {_monster} is not creeper:
		attack {_monster}
```

## Say

Type: Effect
Since: 0.1.1

```pattern
(say|chat|broadcast|send|message) %text%
```

Sends a chat message of up to 256 characters.

### Hello

```sk
say "Hello everyone!"
```

### With values

```sk
say "I have %amount of diamonds% diamonds and I'm at %bot's position%"
```

## Send private message

Type: Effect
Since: 0.1.1

```pattern
(send|message|whisper|tell) %text% to %player%
```

Sends a message only one player sees, using `/msg`.

### To someone by name

```sk
send "The farm is ready" to "Steve"
```

### Answer in private

```sk
on chat:
	if event-message is "where are you":
		send "At %bot's position%" to event-player
```

## Run command

Type: Effect
Since: 0.1.1

```pattern
(run|execute|make) [the] [command] %text%
```

Runs a server command as the bot. It needs permission for it. The `/` is optional.

### Go home

```sk
run command "/home"
```

### With a value

```sk
on chat:
	if event-message is "tp me":
		run command "tp %event-player% %bot's name%"
```

## Print

Type: Effect
Since: 0.1.1

```pattern
(print|log) %value%
```

Writes to the bot's activity, which only you see.

### A note

```sk
print "Starting"
```

### What it carries

```sk
print bot's inventory
```

## Collect items

Type: Effect
Since: 0.1.1

```pattern
(collect|pick up) [nearby|dropped|all] items [within %number% [blocks]]
```

Walks to each item on the ground to pick it up. Looks 16 blocks away unless you say otherwise.

### After mining

```sk
mine nearest oak log
collect items within 6 blocks
```

### All the time

```sk
every 3 seconds:
	collect items within 24 blocks
```

## Hold

Type: Effect
Since: 0.1.1

```pattern
(hold|equip) %item%
```

Takes an item in hand. `equip` wears armour instead.

### A sword

```sk
hold diamond sword
```

### The best there is

```sk
hold diamond pickaxe
if it failed:
	hold iron pickaxe
```

## Eat

Type: Effect
Since: 0.1.1

```pattern
(eat|drink) %item%
```

Takes food or a drink in hand and uses it up.

### Bread

```sk
eat bread
```

### When hungry

```sk
every 10 seconds:
	if bot's food is less than 15:
		eat cooked beef
```

## Drop

Type: Effect
Since: 0.1.1

```pattern
(drop|throw) [%number%] %item%
(drop|throw) all [the] %item%
(drop|throw) everything
```

Throws items on the ground.

### Some

```sk
drop 5 torches
```

### All of one kind

```sk
drop all cobblestone
```

### Hand it over

```sk
on chat:
	if event-message is "give me your stuff":
		go to event-player
		look at event-player
		drop everything
```

## Open chest

Type: Effect
Since: 0.1.1

```pattern
open %block%
```

Walks to a chest, barrel or other container and opens it. Doors, trapdoors and gates open too.

### See what is inside

```sk
open nearest chest
print items in chest
close chest
```

### A certain chest

```sk
open block at 12, 64, 8
if it failed:
	print "The chest is gone"
```

## Take from chest

Type: Effect
Since: 0.1.1

```pattern
take [%number%] %item% from [the] chest
take all [the] %item% from [the] chest
take everything from [the] chest
```

Moves items from the open chest to the bot.

### Some iron

```sk
open nearest chest
take 10 iron ingots from chest
close chest
```

### Everything

```sk
open nearest barrel
take everything from chest
close chest
```

## Put in chest

Type: Effect
Since: 0.1.1

```pattern
(put|store) [%number%] %item% in [the] chest
(put|store) all [the] %item% in [the] chest
(put|store) everything in [the] chest
```

Moves items from the bot to the open chest.

### One kind

```sk
open nearest chest
put all cobblestone in chest
close chest
```

### Several kinds

```sk
open nearest chest
loop "cobblestone", "dirt" and "gravel":
	put all loop-value in chest
close chest
```

## Close chest

Type: Effect
Since: 0.1.1

```pattern
close [the] [chest]
```

Closes the open chest.

### When done

```sk
open nearest chest
take 1 bread from chest
close chest
```

### Peek

```sk
open nearest chest
set {_count} to size of items in chest
close chest
print {_count}
```

## Buy from villager

Type: Effect
Since: 0.1.1

```pattern
buy [%number%] %item% from %villager% [for (at most|up to) %number% [%item%]] [each]
```

Walks to a villager and trades until the bot has that many more. With `for at most`, it only trades if one trade costs no more than that.

### Bookshelves

```sk
buy 5 bookshelves from nearest librarian for at most 10 emeralds
```

### Check that it worked

```sk
buy 12 bread from nearest farmer
if it failed:
	say "Couldn't buy bread: %failure reason%"
```

## Sell to villager

Type: Effect
Since: 0.1.1

```pattern
sell [%number%] %item% to %villager%
sell all [the] %item% to %villager%
```

Walks to a villager and trades items away, until they run out or the villager stops buying.

### All of it

```sk
sell all wheat to nearest farmer
```

### Sell, then buy

```sk
sell 40 wheat to nearest farmer
buy 6 bread from nearest farmer
```

## Set variable

Type: Effect
Since: 0.1.1

```pattern
set %variable% to %value%
```

Remembers something. See the Variable expression for the kinds there are.

### A place

```sk
set {home} to bot's position
```

### A list

```sk
set {jobs::*} to "dig", "sell" and "sleep"
```

### One per player

```sk
on chat:
	set {last::%event-player%} to event-message
```

## Add and remove

Type: Effect
Since: 0.1.1

```pattern
add %value% to %variable%
remove %value% from %variable%
```

Changes a number, or puts things in a list and takes them out.

### Count

```sk
add 1 to {visits}
remove 5 from {visits}
```

### A list

```sk
add "Steve" and "Alex" to {friends::*}
remove "Alex" from {friends::*}
print {friends::*}
```

## Delete variable

Type: Effect
Since: 0.1.1

```pattern
(delete|clear) %variable%
```

Forgets a variable or a whole list.

### One

```sk
delete {home}
```

### A list

```sk
clear {friends::*}
```

## Wait

Type: Effect
Since: 0.1.1

```pattern
wait %time%
```

Pauses this event. Other events carry on.

### Two seconds

```sk
say "Ready..."
wait 2 seconds
say "Go!"
```

### A random time

```sk
set {_n} to random integer between 1 and 5
wait {_n} seconds
```

## Wait until

Type: Effect
Since: 0.1.1

```pattern
wait until %condition% [for (up to|at most) %time%]
```

Pauses until something is true. Without a time limit it waits for as long as it takes.

### Until healed

```sk
wait until bot's health is 20 for up to 1 minute
```

### Until someone comes

```sk
wait until nearest player within 5 blocks exists
say "Hello there"
```

## Stop

Type: Effect
Since: 0.1.1

```pattern
(stop|exit) [[the] trigger]
```

Ends this event here. Other events carry on.

### Nothing to do

```sk
on chat:
	if event-player is not "Steve":
		stop
	say "Yes, boss?"
```

### After a failure

```sk
mine nearest gold ore
if it failed:
	stop
collect items
```

## Stop script

Type: Effect
Since: 0.1.1

```pattern
stop [the|this] script
```

Ends the whole script.

### On command

```sk
on chat:
	if event-message is "stop":
		stop script
```

### When full

```sk
every 5 seconds:
	if bot doesn't have room:
		say "I'm full"
		stop script
```

## Exit loop

Type: Effect
Since: 0.1.1

```pattern
(exit|stop) [the] loop
```

Leaves a loop early.

### When there are none left

```sk
loop 64 times:
	mine nearest coal ore
	if it failed:
		exit loop
```

### Find the first

```sk
loop bot's inventory:
	if loop-item's amount is 64:
		print "Full stack of %loop-item's type%"
		exit loop
```

## Continue

Type: Effect
Since: 0.1.1

```pattern
continue [[the] loop]
```

Skips to the next round of a loop.

### Skip creepers

```sk
loop all monsters within 10 blocks:
	if loop-monster is creeper:
		continue
	attack loop-monster
```

### Skip one number

```sk
loop 5 times:
	if loop-number is 3:
		continue
	print loop-number
```

## Return

Type: Effect
Since: 0.1.1

```pattern
return [%value%]
```

Ends a function and gives a value back.

### A number

```sk
function double(n):
	return {_n} * 2

on start:
	print double(4)
```

### Stop a function early

```sk
function greet(name):
	if {_name} is not set:
		return
	say "Hi %{_name}%"

on start:
	greet("Steve")
```

## Nearest

Type: Expression
Since: 0.1.1

```pattern
[the] (nearest|closest) %kind% [within %number% [blocks]]
[the] nearest (player|monster|villager|mob)
[the] nearest %profession%
[the] nearest dropped %item%
```

The nearest block, mob, player, villager or dropped item. Looks 64 blocks away unless you say otherwise. Not set if there is none.

### A block

```sk
mine nearest diamond ore within 30 blocks
```

### A villager by job

```sk
go to nearest librarian
```

### A dropped item

```sk
if nearest dropped diamond exists:
	go to nearest dropped diamond
```

### From a variable

```sk
set {_wanted} to "emerald ore"
mine nearest {_wanted}
```

## All

Type: Expression
Since: 0.1.1

```pattern
all [the] %kind% [within %number% [blocks]]
```

Everything of a kind, nearest first. Looks 64 blocks away unless you say otherwise.

### Count cows

```sk
say "I see %size of all cows within 30 blocks% cows"
```

### Visit every player

```sk
loop all players within 40 blocks:
	go to loop-player
	say "Hi %loop-player%"
```

## Player by name

Type: Expression
Since: 0.1.1

```pattern
[the] player (named|called) %text%
```

A player the bot can see. Most actions also take the name on its own.

### Is Steve here

```sk
if player named "Steve" exists:
	follow "Steve" for 1 minute
```

### How far

```sk
print distance to player named "Steve"
```

## Bot

Type: Expression
Since: 0.1.1

```pattern
bot
```

The bot that runs the script. On its own it is the place where the bot is.

### Look underneath

```sk
print block below bot
```

### Distance

```sk
print distance between bot and nearest chest
```

## Health

Type: Expression
Since: 0.1.1

```pattern
%bot/entity%'s health
health of %bot/entity%
```

From 0 to 20 for the bot and most players. Two is one heart. For other players and mobs, only what the server tells the bot.

### Of the bot

```sk
say "I have %bot's health% of 20 health"
```

### Weak enough

```sk
set {_cow} to nearest cow
if {_cow}'s health is less than 5:
	attack {_cow}
```

## Food level

Type: Expression
Since: 0.1.1

```pattern
bot's (food|food level|hunger)
```

From 0 to 20. The bot can't sprint below 7 and starves at 0.

### Eat in time

```sk
if bot's food < 14:
	eat bread
```

### Report it

```sk
print "Food: %bot's food%"
```

## Level

Type: Expression
Since: 0.1.1

```pattern
bot's level
```

The bot's experience level.

### Enough to enchant

```sk
if bot's level is at least 30:
	say "Ready to enchant"
```

### Report it

```sk
print "Level %bot's level%"
```

## Position

Type: Expression
Since: 0.1.1

```pattern
%bot/entity/block%'s (position|location)
%bot/entity/block%'s (x|y|z)
```

Where something is, or one of its coordinates.

### Remember a place

```sk
set {mine} to nearest iron ore's position
```

### Deep underground

```sk
if bot's y is less than 0:
	say "It's dark down here"
```

### Where is Steve

```sk
set {_steve} to player named "Steve"
print "%{_steve}'s x%, %{_steve}'s z%"
```

## World

Type: Expression
Since: 0.1.1

```pattern
bot's world
```

The world the bot is in: `overworld`, `the nether` or `the end`.

### In the Nether

```sk
if bot's world is "the nether":
	say "It's hot here"
```

### Remember it

```sk
set {world} to bot's world
```

## Name and type

Type: Expression
Since: 0.1.1

```pattern
%bot/entity%'s name
%entity/item/block%'s (type|kind)
```

What something is called, or what kind of thing it is.

### Of the bot

```sk
say "I am %bot's name%"
```

### Of a mob

```sk
print nearest monster's type
```

## Profession

Type: Expression
Since: 0.1.1

```pattern
%villager%'s (profession|job)
```

A villager's job, such as `farmer`.

### Who is this

```sk
print nearest villager's job
```

### Look for unemployed ones

```sk
loop all villagers within 30 blocks:
	if loop-villager's job is "none":
		print "No job, at %loop-villager's position%"
```

## Inventory

Type: Expression
Since: 0.1.1

```pattern
bot's inventory
```

Everything the bot carries, as a list of items.

### Read it out

```sk
loop bot's inventory:
	print loop-item
```

### How many slots are used

```sk
print size of bot's inventory
```

## Held item

Type: Expression
Since: 0.1.1

```pattern
bot's (held item|tool)
```

The item in the bot's hand.

### What is it

```sk
say "I'm holding %bot's held item%"
```

### Remember and switch back

```sk
set {_before} to bot's held item
eat bread
hold {_before}
```

## Amount of item

Type: Expression
Since: 0.1.1

```pattern
(amount|number) of %item%
(amount|number) of %item% in [the] chest
%item%'s (amount|count)
```

How many the bot carries, or how many are in the open chest.

### Progress

```sk
say "%amount of oak logs% of 64 logs"
```

### In a chest

```sk
open nearest chest
print amount of iron ingots in chest
close chest
```

## Items in chest

Type: Expression
Since: 0.1.1

```pattern
[all] [the] items in [the] chest
```

Everything in the open chest, as a list of items.

### List them

```sk
open nearest chest
loop items in chest:
	print loop-item
close chest
```

### Is it empty

```sk
open nearest chest
if items in chest is empty:
	say "Nothing here"
close chest
```

## Block at

Type: Expression
Since: 0.1.1

```pattern
[the] block at %place%
[the] block (above|over|below|under) %place%
```

The block in a certain place. Not set if that part of the world isn't loaded.

### By coordinates

```sk
if block at 10, 64, 5 is air:
	say "Someone took the block!"
```

### Above something

```sk
print block above nearest chest
```

## Distance

Type: Expression
Since: 0.1.1

```pattern
distance (between|from) %place% (and|to) %place%
distance to %place%
```

How far apart two things are, in blocks.

### To the bot

```sk
print distance to nearest player
```

### Rounded

```sk
set {home} to 0, 64, 0
say "%round(distance to {home})% blocks from home"
```

## Size of list

Type: Expression
Since: 0.1.1

```pattern
(size|amount|number) of %list%
```

How many things are in a list.

### A variable

```sk
add "a" and "b" to {list::*}
print size of {list::*}
```

### Mobs

```sk
print size of all sheep within 20 blocks
```

## Random

Type: Expression
Since: 0.1.1

```pattern
[a] random (integer|whole number|number) (between|from) %number% (and|to) %number%
[a] random element (of|from|out of) %list%
```

A random number, or a random thing from a list.

### Roll a dice

```sk
on chat:
	if event-message is "roll":
		say "%event-player% rolled %random integer between 1 and 6%"
```

### Pick a greeting

```sk
say random element of "Hi", "Hello" and "Hey"
```

### Wander

```sk
loop 5 times:
	go to location(random integer between -20 and 20, 64, random integer between -20 and 20)
```

## Trades of villager

Type: Expression
Since: 0.1.1

```pattern
trades (of|from) %villager%
%trade%'s (result|price|stock|trades left)
```

What a villager offers. A trade has a result, a price and how often it can still be made.

### List them

```sk
loop trades of nearest villager:
	print "%loop-trade%, %loop-trade's stock% left"
```

### Find a bargain

```sk
loop trades of nearest librarian:
	if loop-trade's price's amount is at most 5:
		print "Cheap: %loop-trade%"
```

## Failure reason

Type: Expression
Since: 0.1.1

```pattern
[the] [failure] reason
```

Why the last action couldn't be done, as text.

### Tell someone

```sk
go to 5000, 64, 5000 for up to 10 seconds
if it failed:
	say "I couldn't: %failure reason%"
```

### Write it down

```sk
hold trident
if it failed:
	print failure reason
```

## Text upper case, lower case and length

Type: Expression
Since: 0.1.1

```pattern
(uppercase|lowercase|length) of %text%
%text%'s (uppercase|lowercase|length)
```

Changes the letters of a text, or counts its characters.

### Shout back

```sk
on chat:
	say uppercase of event-message
```

### Long messages

```sk
on chat:
	if length of event-message is greater than 100:
		say "That's a lot of words"
```

## Loop value

Type: Expression
Since: 0.1.1

```pattern
loop-(value|index|number)
loop-(block|player|item|entity|villager|monster|trade)
```

The current thing in a loop, and its place in the list. After looping a kind of thing you can use its name, such as `loop-block`.

### A list

```sk
add "red", "green" and "blue" to {colours::*}
loop {colours::*}:
	print "%loop-index%: %loop-value%"
```

### Blocks

```sk
loop all chests within 10 blocks:
	print loop-block's position
```

## Variable

Type: Expression
Since: 0.1.1

```pattern
{name}
{_name}
{list::*}
{list::%value%}
```

`{name}` can be used by the whole script until it ends. `{_name}` belongs only to the event or function it is in. `{list::*}` is a list and `{list::1}` is one thing in it.

### For the whole script

```sk
on start:
	set {home} to bot's position

on chat:
	if event-message is "go home":
		go to {home}
```

### Only here

```sk
on chat:
	set {_answer} to "You said: %event-message%"
	say {_answer}
```

### One per player

```sk
on chat:
	add 1 to {points::%event-player%}
	say "%event-player% has %{points::%event-player%}% points"
```

## Arithmetic

Type: Expression
Since: 0.1.1

```pattern
%number% (+|-|*|/|^) %number%
```

Works out a sum. Use brackets to group. A `+` between texts joins them.

### Half

```sk
set {_half} to amount of bread / 2
print {_half}
```

### Grouped

```sk
print (2 + 3) * 4
```

### Join texts

```sk
print "Hello " + bot's name
```

## Text

Type: Type
Since: 0.1.1

```pattern
"text"
"text with a %value% in it"
```

Words between quotes. Put a value inside between percent signs. Write `%%` for a percent sign and `""` for a quote.

### With a value

```sk
say "Health: %bot's health%"
```

### A percent sign and quotes

```sk
say "I'm 100%% sure he said ""yes"""
```

## Number

Type: Type
Since: 0.1.1

```pattern
5
2.5
-3
```

A whole number or one with a decimal point.

### Whole

```sk
set {count} to 5
```

### Decimal

```sk
set {half} to 0.5
print {half} * 3
```

## Time

Type: Type
Since: 0.1.1

```pattern
%number% (tick|second|minute|hour)[s]
```

A length of time. There are 20 ticks in a second.

### Wait

```sk
wait 5 ticks
wait 1.5 seconds
```

### From a variable

```sk
set {_n} to 10
wait {_n} seconds
```

## Place

Type: Type
Since: 0.1.1

```pattern
%number%, %number%, %number%
location(%number%, %number%, %number%)
```

A spot in the world: x, y and z. Blocks, mobs and players can be used as a place too.

### Coordinates

```sk
go to 10, 64, -5
```

### Worked out

```sk
go to location(bot's x + 10, bot's y, bot's z)
```

## Item

Type: Type
Since: 0.1.1

```pattern
[%number%] %name%
```

An item by its name in the game, singular or plural, with a number if you want more than one.

### One and many

```sk
hold torch
drop 5 torches
```

### From a text

```sk
set {_item} to "iron ingot"
drop all {_item}
```

## Block

Type: Type
Since: 0.1.1

```pattern
%name%
```

A block by its name in the game, singular or plural. One found with `nearest`, `all` or `block at` also has a position.

### Compare it

```sk
if block below bot is sand or gravel:
	say "Careful, this can fall"
```

### Keep one

```sk
set {_ore} to nearest gold ore
if {_ore} is set:
	mine {_ore}
```

## Entity

Type: Type
Since: 0.1.1

```pattern
player
monster
villager
%mob name%
```

A mob, player or dropped item. A variable that holds one keeps following it as it moves.

### A kind of mob

```sk
go to nearest horse
```

### Keep one

```sk
set {_target} to nearest zombie
while {_target} is alive:
	attack {_target}
```

## List

Type: Type
Since: 0.1.1

```pattern
%value%, %value% and %value%
{name::*}
```

Several things in order.

### Written out

```sk
loop "one", "two" and "three":
	say loop-value
```

### In a variable

```sk
set {names::*} to "Steve" and "Alex"
say "Hello %{names::*}%"
```

## True or false

Type: Type
Since: 0.1.1

```pattern
true
false
```

Yes or no. A condition on its own takes a variable that holds one.

### A switch

```sk
on start:
	set {guarding} to true

on chat:
	if event-message is "rest":
		set {guarding} to false

every 1 second:
	if {guarding} is true:
		attack nearest monster within 8 blocks
```

### Compare

```sk
set {ready} to false
if {ready} is false:
	print "Not yet"
```

## Round

Type: Function
Since: 0.1.1

```pattern
round(%number%)
floor(%number%)
ceil(%number%)
```

Turns a number into a whole one: the nearest, the one below or the one above.

### Distance

```sk
say "%round(distance to nearest player)% blocks away"
```

### Down and up

```sk
print floor(2.7)
print ceil(2.1)
```

## Smallest and largest

Type: Function
Since: 0.1.1

```pattern
min(%number%, %number%)
max(%number%, %number%)
```

The smaller or the larger of two numbers.

### Never more than a stack

```sk
set {_n} to min(amount of dirt, 64)
print {_n}
```

### Never below zero

```sk
set {_n} to max({_n} - 5, 0)
```

## Remainder

Type: Function
Since: 0.1.1

```pattern
mod(%number%, %number%)
```

What is left after dividing.

### Every third time

```sk
loop 9 times:
	if mod(loop-number, 3) is 0:
		print loop-number
```

### Even or odd

```sk
if mod(size of all players, 2) is 0:
	say "Even teams"
```

## Absolute value and square root

Type: Function
Since: 0.1.1

```pattern
abs(%number%)
sqrt(%number%)
```

A number without its minus sign, or its square root.

### How far apart in height

```sk
print abs(bot's y - 64)
```

### Square root

```sk
print sqrt(16)
```

## Location

Type: Function
Since: 0.1.1

```pattern
location(%number%, %number%, %number%)
```

Makes a place out of three numbers, which can be worked out. Also `place(...)`.

### Ten blocks east

```sk
go to location(bot's x + 10, bot's y, bot's z)
```

### In a grid

```sk
loop 4 times:
	go to location(loop-number * 5, 64, 0)
```

## If

Type: Section
Since: 0.1.1

```pattern
if %condition%:
else if %condition%:
else:
```

Runs the lines below it only when something is true. A condition on a line of its own, without `if`, ends the event unless it is true.

### Three ways

```sk
if bot's health is 20:
	say "Perfect"
else if bot's health is at least 10:
	say "Fine"
else:
	say "Help!"
```

### Without if

```sk
on chat:
	event-player is "Steve"
	event-message contains "jump"
	jump
```

## Loop times

Type: Section
Since: 0.1.1

```pattern
loop %number% times:
```

Repeats the lines below it. `loop-number` counts from 1.

### Count

```sk
loop 3 times:
	say loop-number
	wait 1 second
```

### As many as needed

```sk
set {_need} to 10 - amount of oak logs
loop {_need} times:
	mine nearest oak log
collect items
```

## Loop list

Type: Section
Since: 0.1.1

```pattern
loop %list%:
```

Runs the lines below it once for each thing in a list.

### Blocks

```sk
loop all coal ore within 16 blocks:
	mine loop-block
```

### A variable

```sk
add "dig" and "rest" to {jobs::*}
loop {jobs::*}:
	print "%loop-index% is %loop-value%"
```

### Players

```sk
loop all players within 20 blocks:
	send "Hi" to loop-player
```

## While

Type: Section
Since: 0.1.1

```pattern
while %condition%:
```

Repeats the lines below it as long as something is true.

### Until nothing is left

```sk
while bot has oak log:
	drop 1 oak log
	wait 5 ticks
```

### Follow by hand

```sk
while nearest player is not within 3 blocks:
	go to nearest player
```

## Function

Type: Structure
Since: 0.1.1

```pattern
function <name>([<name>[: <type>], ...]) [:: <type>]:
```

Gives a name to lines you use more than once. The values you pass arrive as local variables. The types are optional.

### Store something

```sk
function store(item):
	open nearest chest
	put all {_item} in chest
	close chest

on start:
	store("cobblestone")
	store("dirt")
```

### Give a value back

```sk
function middle(a: number, b: number) :: number:
	return ({_a} + {_b}) / 2

on start:
	print middle(4, 10)
```

## Options

Type: Structure
Since: 0.1.1

```pattern
options:
	<name>: <value>
```

Settings at the top of a script. `{@name}` is replaced by the value before the script runs.

### One place to change things

```sk
options:
	ore: diamond ore
	range: 40

on start:
	mine nearest {@ore} within {@range} blocks
```

### In a text

```sk
options:
	owner: Steve

on chat:
	if event-player is "{@owner}":
		say "Yes, {@owner}?"
```

## Comment

Type: Structure
Since: 0.1.1

```pattern
# <anything>
```

A note for people. The bot skips it.

### On its own line

```sk
# Say hello when the script starts
say "Hello"
```

### After a line

```sk
wait 5 seconds # give the server some time
```

## On respawn

Type: Event
Since: 0.2.0

```pattern
on [bot] respawn:
```

Runs when the bot is back after dying.

Values:

- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Go back to work

```sk
on respawn:
	go to 100, 64, -20
	if it failed:
		say "I can't find my way back"
```

### Get dressed again

```sk
on respawn:
	open nearest chest within 20 blocks
	take everything from chest
	close chest
	wear best armour
```

## On world change

Type: Event
Since: 0.2.0

```pattern
on [bot] world change:
```

Runs when the bot arrives in another world, such as through a portal.

Values:

- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Say where it is

```sk
on world change:
	print "Now in %event-world%"
```

### Leave the Nether

```sk
on world change:
	if event-world is "the nether":
		run command "/home"
```

## On health change

Type: Event
Since: 0.2.0

```pattern
on health change:
```

Runs when the bot's health goes up or down.

Values:

- `event-health`: the health it has now, from 0 to 20
- `event-change`: how much it changed, below 0 if it lost health
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Write it down

```sk
on health change:
	print "Health is %event-health% (%event-change%)"
```

### Leave when it gets dangerous

```sk
on health change:
	if event-health is less than 6:
		run command "/home"
```

## On heal

Type: Event
Since: 0.2.0

```pattern
on (heal|healing):
```

Runs when the bot gets health back.

Values:

- `event-health`: the health it has now, from 0 to 20
- `event-change`: how much it got
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Say it

```sk
on heal:
	print "Healed %event-change%, now %event-health%"
```

### Carry on when healthy

```sk
on heal:
	if event-health is 20:
		say "Ready to fight again"
```

## On hunger change

Type: Event
Since: 0.2.0

```pattern
on (hunger|food) [level|bar] change:
```

Runs when the bot's food bar goes up or down.

Values:

- `event-food`: the food level now, from 0 to 20
- `event-change`: how much it changed, below 0 if it got hungrier
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Eat in time

```sk
on hunger change:
	if event-food is at most 14:
		eat bread
```

### Ask for food

```sk
on food change:
	if event-food is less than 4:
		say "Does anyone have food for me?"
```

## On level change

Type: Event
Since: 0.2.0

```pattern
on [bot] level change:
```

Runs when the bot's experience level changes.

Values:

- `event-level`: the level now
- `event-change`: how many levels it gained, or lost if below 0
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Celebrate

```sk
on level change:
	if event-change is greater than 0:
		say "Level %event-level%!"
```

### Stop at level 30

```sk
on level change:
	if event-level is at least 30:
		stop script
```

## On experience change

Type: Event
Since: 0.2.0

```pattern
on (experience|xp) change:
```

Runs when the bot collects or spends experience points.

Values:

- `event-experience`: all its points now
- `event-change`: how many it got, or spent if below 0
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Count it

```sk
on experience change:
	if event-change is greater than 0:
		add event-change to {collected}
```

### Write it down

```sk
on xp change:
	print "%event-experience% points"
```

## On potion effect

Type: Event
Since: 0.2.0

```pattern
on potion effect [start] [of %effect%]:
on potion effect end [of %effect%]:
```

Runs when the bot gets a potion effect, or when one ends.

Values:

- `event-effect`: the name of the effect, such as `fire resistance`
- `event-level`: 1 for the plain effect and 2 for the stronger one. Only at the start
- `event-time`: how long it lasts. Only at the start, and not if it lasts forever
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### What was that

```sk
on potion effect:
	print "%event-effect% %event-level% for %event-time%"
```

### Milk against poison

```sk
on potion effect of poison:
	drink milk bucket
```

### When it wears off

```sk
on potion effect end of speed:
	say "I am slow again"
```

## On pickup

Type: Event
Since: 0.2.0

```pattern
on (pickup|pick up|item pickup) [of %items%]:
```

Runs when the bot picks something up. Name an item, or a group like `any ore`, to only hear of that.

Values:

- `event-item`: what it picked up, with how many
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Diamonds!

```sk
on pickup of diamond:
	say "Found %event-item%"
```

### Throw rubbish away

```sk
on pickup of rotten flesh or poisonous potato:
	wait 1 second
	drop event-item
```

### Everything

```sk
on pickup:
	print "Picked up %event-item%"
```

## On inventory change

Type: Event
Since: 0.2.0

```pattern
on inventory [slot] change [of %items%]:
```

Runs for every slot of the bot's inventory that changes.

Values:

- `event-slot`: the number of the slot, from 0 to 35
- `event-item`: what is in it now
- `event-old-item`: what was in it before
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Watch it

```sk
on inventory change:
	print "Slot %event-slot%: %event-old-item% became %event-item%"
```

### Low on torches

```sk
on inventory change of torch:
	if amount of torches is less than 5:
		say "Nearly out of torches"
```

## On held item change

Type: Event
Since: 0.2.0

```pattern
on (held item|tool) change [to %items%]:
```

Runs when the bot holds something else.

Values:

- `event-item`: what it holds now
- `event-old-item`: what it held before
- `event-slot`: the hotbar slot, from 0 to 8
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Write it down

```sk
on held item change:
	print "Now holding %event-item%"
```

### Any sword

```sk
on tool change to any sword:
	print "Ready to fight"
```

## On tool break

Type: Event
Since: 0.2.0

```pattern
on (tool|item) break [of %items%]:
```

Runs when something the bot uses or wears is worn out and breaks.

Values:

- `event-item`: what broke
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Take the next one

```sk
on tool break of any pickaxe:
	hold any pickaxe
	if it failed:
		say "I have no pickaxes left"
```

### Say it

```sk
on tool break:
	print "Broke my %name of event-item%"
```

## On break

Type: Event
Since: 0.2.0

```pattern
on [block] (break|breaking) [of %blocks%]:
```

Runs when a player or the bot breaks a block near the bot. For the bot that means with `mine` or `harvest`.

Values:

- `event-block`: the block that is gone
- `event-location`: where the block is
- `event-player`: the name of who broke it, if the bot could tell
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Someone found diamonds

```sk
on break of diamond ore or deepslate diamond ore:
	say "Nice one, %event-player%!"
```

### Any ore

```sk
on break of any ore:
	print "%event-player% broke %event-block%"
```

### Guard a wall

```sk
on break of stone bricks:
	say "Please leave that wall alone, %event-player%"
```

## On place

Type: Event
Since: 0.2.0

```pattern
on [block] (place|placing) [of %blocks%]:
```

Runs when a player or the bot places a block within about 16 blocks of the bot.

Values:

- `event-block`: the new block
- `event-location`: where the block is
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Watch out for lava

```sk
on place of tnt:
	say "Is that TNT at %event-location%?"
```

### Everything

```sk
on place:
	print "Someone placed %event-block%"
```

## On block change

Type: Event
Since: 0.2.0

```pattern
on block change [of %blocks%]:
```

Runs when a block within 16 blocks of the bot turns into something else, for whatever reason: it is broken, grows, opens or moves. With a name it runs when a block turns into that.

Values:

- `event-block`: what is there now, which is `air` if it is gone
- `event-location`: where the block is
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Obsidian

```sk
on block change of obsidian:
	mine event-block
```

### A door

```sk
on block change of any door:
	if event-block is open:
		print "The door opened"
```

## On chest open and close

Type: Event
Since: 0.2.0

```pattern
on chest (open|opening):
on chest (close|closing):
```

Runs when a player opens or closes a chest or shulker box near the bot. The bot itself counts too.

Values:

- `event-block`: the chest
- `event-location`: where the block is
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Who is there

```sk
on chest open:
	say "Hands off, %nearest player%"
```

### Check it afterwards

```sk
on chest close:
	print "The chest at %event-location% was closed"
```

## On inventory open and close

Type: Event
Since: 0.2.0

```pattern
on inventory open:
on inventory close:
```

Runs when a chest, menu or other screen opens or closes for the bot. Servers use these for shops and menus.

Values:

- `event-title`: the title of the screen, such as `Chest`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Read a menu

```sk
on inventory open:
	print "Opened %event-title%"
```

### Afterwards

```sk
on inventory close:
	print "Closed %event-title%"
```

## On spawn

Type: Event
Since: 0.2.0

```pattern
on [entity|mob] (spawn|spawning) [of %entities%]:
```

Runs when a mob or player appears near the bot, because it spawned or because it came into view. Dropped items don't count. Use `monster` for all hostile mobs.

Values:

- `event-entity`: what appeared
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Creeper

```sk
on spawn of creeper:
	say "There is a creeper!"
```

### Any monster

```sk
on spawn of monster:
	print "%event-entity% at %position of event-entity%"
```

## On death of a mob

Type: Event
Since: 0.2.0

```pattern
on entity death:
on death of %entities%:
```

Runs when a mob or another player dies near the bot. `on death` alone is about the bot.

Values:

- `event-entity`: what died
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Count zombies

```sk
on death of zombie:
	add 1 to {zombies}
	print "%{zombies}% zombies so far"
```

### Collect what it drops

```sk
on entity death:
	wait 1 second
	collect items within 10 blocks
```

## On damage of a mob

Type: Event
Since: 0.2.0

```pattern
on entity damage:
on damage of %entities%:
```

Runs when a mob or another player gets hurt near the bot. `on damage` alone is about the bot.

Values:

- `event-entity`: what got hurt
- `event-attacker`: the mob or player who did it, if any. Also `attacker`
- `event-cause`: how it happened, such as `player attack`, `fall` or `lava`. Also `damage cause`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Protect the cows

```sk
on damage of cow:
	if event-attacker is a player:
		say "Leave my cows alone, %event-attacker%!"
```

### Help a friend

```sk
on damage of player:
	if event-entity is "Steve":
		attack event-attacker
```

## On mount and dismount

Type: Event
Since: 0.2.0

```pattern
on mount:
on dismount:
```

Runs when the bot gets on or off a horse, boat or anything else.

Values:

- `event-entity`: what it rides or rode
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Say it

```sk
on mount:
	print "On a %event-entity%"
```

### Off again

```sk
on dismount:
	print "Off the %event-entity%"
```

## On explosion

Type: Event
Since: 0.2.0

```pattern
on (explosion|explode):
```

Runs when something explodes near the bot.

Values:

- `event-location`: the middle of the explosion
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Where was it

```sk
on explosion:
	print "Boom at %event-location%"
```

### Tell the others

```sk
on explosion:
	if distance to event-location is less than 20:
		say "That was close"
```

## On weather change

Type: Event
Since: 0.2.0

```pattern
on weather change:
on rain (start|stop):
on thunder start:
```

Runs when the weather changes.

Values:

- `event-weather`: `rain`, `thunder` or `clear`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Read it out

```sk
on weather change:
	say "The weather is now %event-weather%"
```

### Go inside

```sk
on rain start:
	go to {home}
```

### Sleep through it

```sk
on thunder start:
	sleep
```

## On private message

Type: Event
Since: 0.2.0

```pattern
on (private message|whisper|direct message):
```

Runs when a player sends the bot a private message with `/msg` or `/tell`. `on chat` hears these too.

Values:

- `event-player`: the name of who sent it. Also `player`
- `event-message`: what they said. Also `message`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Answer

```sk
on private message:
	send "You said %event-message%" to event-player
```

### Secret orders

```sk
on whisper:
	if player is "Steve":
		if message is "come":
			go to player
```

## On server message

Type: Event
Since: 0.2.0

```pattern
on (server|system) message:
```

Runs when a line that no player wrote appears in the chat, such as an announcement or the answer to a command. Be careful with running commands here, since their answers run it again.

Values:

- `event-message`: the text. Also `message`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Wait for a word

```sk
on server message:
	if event-message contains "restarting":
		stop script
```

### Write it down

```sk
on server message:
	print "Server: %event-message%"
```

## On title, action bar and boss bar

Type: Event
Since: 0.2.0

```pattern
on title:
on action bar:
on boss bar:
```

Runs when the server shows a big title, a text above the hotbar or a new name on a boss bar.

Values:

- `event-message`: the text. Also `message`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### A mini game starts

```sk
on title:
	if event-message contains "Go":
		say "Good luck!"
```

### Above the hotbar

```sk
on action bar:
	print event-message
```

### A boss

```sk
on boss bar:
	print "Boss: %event-message%"
```

## On arrive

Type: Event
Since: 0.2.0

```pattern
on (arrive|arrival):
```

Runs each time a `go to` gets where it wanted.

Values:

- `event-location`: where the bot is
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Say it

```sk
on arrive:
	say "I am here"
```

### Leave a trail

```sk
on arrive:
	add event-location to {trail::*}
```

## At a time

Type: Event
Since: 0.2.0

```pattern
at (%hour%:%minute% [am|pm]|noon|midnight):
```

Runs at a time of day in the world. The sun rises at about 6:00 and sets at about 18:00, and a day takes 20 minutes.

Values:

- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Bed time

```sk
at 19:00:
	sleep
```

### Every noon

```sk
at noon:
	say "Lunch time!"
```

### In the morning

```sk
at 6:30 am:
	harvest all wheat within 20 blocks and replant
```

## On coming near

Type: Event
Since: 0.2.0

```pattern
on %entities% coming within %number% blocks:
on %entities% leaving %number% blocks:
```

Runs when a mob or player comes this close to the bot, or gets farther away again. Works from 1 to 128 blocks, but only as far as the bot can see. Use `monster` for all hostile mobs and `entity` for anything.

Values:

- `event-entity`: what came or left
- `event-player`: its name if it is a player
- `event-world`: the world the bot is in, such as `overworld` or `the nether`

### Greet

```sk
on player coming within 5 blocks:
	say "Hello %event-player%!"
```

### Fight what comes close

```sk
on monster coming within 6 blocks:
	hold best weapon
	kill event-entity for up to 20 seconds
```

### Goodbye

```sk
on player leaving 20 blocks:
	print "%event-player% is gone"
```

## Place

Type: Effect
Since: 0.2.0

```pattern
place %item% (at|on|above|against|below) %block/place%
```

Walks there and places a block. `at` puts it in that spot, `on` on top of a block, `below` under it and `against` on its side. The spot must be free and next to another block. If the bot is in the way it steps aside.

### Light

```sk
place torch on block below bot
```

### On a wall

```sk
place torch against nearest stone bricks
```

### At a spot

```sk
place crafting table at 10, 64, 5
if it failed:
	print failure reason
```

## Fill

Type: Effect
Since: 0.2.0

```pattern
fill %place% to %place% with %item%
```

Places blocks everywhere between two corners, where there is nothing yet. Up to 512 blocks, and at least one must be next to something. Works for lines and walls the bot can reach.

### A wall

```sk
fill 0, 64, 0 to 5, 65, 0 with cobblestone
```

### A line of torches would need gaps

```sk
loop 5 times:
	place torch on block at location(loop-number * 4, 63, 0)
```

## Use item on

Type: Effect
Since: 0.2.0

```pattern
use %item% on %block/entity%
(use|right click) %block/entity% with %item%
use held item on %block/entity%
```

Takes an item in hand, walks up to a block or mob and right-clicks it. This is how buckets, hoes, bone meal, leads, name tags and flint and steel work.

### Grow wheat

```sk
use bone meal on nearest wheat
```

### Make a field

```sk
use iron hoe on nearest grass block
```

### Name a cow

```sk
use name tag on nearest cow
```

## Left-click

Type: Effect
Since: 0.2.0

```pattern
(left click|punch) %block/entity%
```

Left-clicks a block once without breaking it, or hits a mob once. Some blocks, such as grass, break at once as they do for players.

### A note block

```sk
left click nearest note block
```

### A mob

```sk
punch nearest zombie
```

## Press, pull and ring

Type: Effect
Since: 0.2.0

```pattern
(press|push|pull|flip|ring) %block%
```

Other words for `use`, for blocks like buttons, levers and bells.

### A button

```sk
press nearest stone button
```

### A bell

```sk
ring nearest bell
```

## Open and close doors

Type: Effect
Since: 0.2.0

```pattern
(open|close|toggle) %blocks%
```

Opens or closes doors, trapdoors and fence gates. Does nothing if they already are. Iron doors only open with redstone.

### Close the door behind you

```sk
open nearest oak door
go to {inside}
close nearest oak door
```

### All gates

```sk
close all fence gates within 20 blocks
```

### The other way round

```sk
toggle nearest trapdoor
```

## Turn on and off

Type: Effect
Since: 0.2.0

```pattern
(turn|switch) (on|off) %blocks%
(activate|deactivate) %blocks%
```

Uses a lever or button, but only if it isn't already that way.

### Lights

```sk
turn on nearest lever
```

### At night

```sk
at 18:00:
	turn on nearest lever

at 6:00:
	turn off nearest lever
```

## Plant

Type: Effect
Since: 0.2.0

```pattern
plant %item% (on|in|at) %block/place%
```

Puts seeds, a sapling or another plant in the ground.

### Wheat

```sk
plant wheat seeds on nearest farmland
```

### A tree

```sk
plant oak sapling on block at 10, 63, 4
```

## Harvest

Type: Effect
Since: 0.2.0

```pattern
harvest %blocks% [and replant]
```

Breaks crops that are fully grown and leaves the others alone. With `and replant` it plants the same again. Works for wheat, carrots, potatoes, beetroots, nether wart, cocoa and sweet berries.

### A whole field

```sk
harvest all wheat within 20 blocks and replant
collect items within 20 blocks
```

### A farm that keeps going

```sk
every 5 minutes:
	harvest all carrots within 20 blocks and replant
	collect items within 20 blocks
```

## Sleep

Type: Effect
Since: 0.2.0

```pattern
sleep [in %block%]
```

Gets into a bed, the nearest one if you don't say which. If the game doesn't allow it, `failure reason` says why.

### Each night

```sk
at 19:00:
	sleep
	if it failed:
		print failure reason
```

### A certain bed

```sk
sleep in nearest red bed
```

## Wake up

Type: Effect
Since: 0.2.0

```pattern
wake up
get out of bed
```

Gets out of bed.

### A short nap

```sk
sleep
wait 3 seconds
wake up
```

### When something comes

```sk
on monster coming within 8 blocks:
	if bot is sleeping:
		wake up
```

## Wear

Type: Effect
Since: 0.2.0

```pattern
(wear|put on|equip) %items%
(wear|equip) best armour
equip bot with %items%
```

Puts on armour or an elytra. What was there goes back into the inventory. `best armour` picks the strongest the bot has for each place. `equip` with anything but armour takes it in hand.

### One piece

```sk
wear diamond chestplate
```

### Whatever there is

```sk
wear any helmet
```

### The best there is

```sk
wear best armour
print "I am wearing %bot's armour%"
```

## Take off

Type: Effect
Since: 0.2.0

```pattern
(take off|unequip) (%item%|everything|all armour)
```

Takes off armour.

### One piece

```sk
take off helmet
```

### All of it

```sk
take off everything
```

### Swap an elytra for armour

```sk
if bot is wearing elytra:
	take off elytra
	wear any chestplate
```

## Off hand

Type: Effect
Since: 0.2.0

```pattern
hold %item% in off hand
swap hands
```

Puts an item in the off hand, or swaps what is in both hands.

### A shield

```sk
hold shield in off hand
```

### A torch while digging

```sk
hold torch
swap hands
hold best tool for stone
```

## Select slot

Type: Effect
Since: 0.2.0

```pattern
(select|switch to|hold) slot %number%
```

Holds whatever is in that slot of the hotbar, from 0 to 8.

### The first

```sk
select slot 0
```

### Go through all

```sk
loop 9 times:
	select slot (loop-number - 1)
	print bot's held item
```

## Move and drop slots

Type: Effect
Since: 0.2.0

```pattern
(move|swap) slot %number% (to|with) slot %number%
drop slot %number%
drop held item
```

Works with the numbers of the bot's slots: 0 to 8 are the hotbar and 9 to 35 the rest.

### To the hotbar

```sk
move slot 20 to slot 1
```

### Empty the hotbar

```sk
loop 9 times:
	drop slot (loop-number - 1)
```

### What it holds

```sk
drop held item
```

## Chest slots

Type: Effect
Since: 0.2.0

```pattern
take slot %number% from chest
put [%number%] %item% in slot %number% [of chest]
```

Takes from or puts into one slot of the open chest or other screen. The first slot is 0.

### The first slot

```sk
open nearest chest
take slot 0 from chest
close chest
```

### A brewing stand

```sk
open nearest brewing stand
put 1 nether wart in slot 3 of chest
close chest
```

### A menu

```sk
on inventory open:
	take slot 13 from chest
```

## Craft

Type: Effect
Since: 0.2.0

```pattern
craft [%number%] %item% [using %block%]
```

Crafts until there are that many more. Uses a crafting table within 32 blocks when the recipe needs one. The bot must have the ingredients: it doesn't craft planks for a chest by itself. `any` tries whatever it has the items for.

### Planks and sticks

```sk
craft 8 oak planks
craft 4 sticks
```

### A pickaxe

```sk
craft iron pickaxe using nearest crafting table
if it failed:
	print failure reason
```

### Whatever wood there is

```sk
craft any planks
```

## Smelt

Type: Effect
Since: 0.2.0

```pattern
(smelt|cook) [%number%|all] %item% [(using|in) %block%] [with %item%]
```

Puts items and fuel in a furnace, blast furnace or smoker, waits and takes the result. Uses one within 32 blocks and coal, charcoal, planks or logs unless you say otherwise. Each item takes 10 seconds, or 5 in a blast furnace or smoker.

### Iron

```sk
smelt all raw iron
```

### Dinner

```sk
cook 5 beef in nearest smoker
eat cooked beef
```

### A certain fuel

```sk
smelt 8 sand with charcoal
```

## Rename

Type: Effect
Since: 0.2.0

```pattern
rename %item% to %text% [using %block%]
```

Renames an item on an anvil within 32 blocks. This costs a level.

### A sword

```sk
rename diamond sword to "Sting"
```

### At a certain anvil

```sk
rename iron pickaxe to "Digger" using nearest anvil
if it failed:
	print failure reason
```

## Feed and breed

Type: Effect
Since: 0.2.0

```pattern
(feed|breed) %entities% [with %item%]
feed %item% to %entities%
```

Gives animals something they like, or the item you say. Feed two grown ones of a kind to get a baby.

### Breed cows

```sk
feed all cows within 10 blocks
```

### With something certain

```sk
feed all pigs within 10 blocks with carrot
```

### Heal a dog

```sk
feed cooked beef to nearest wolf
```

## Shear and milk

Type: Effect
Since: 0.2.0

```pattern
shear %entities%
milk %entity%
```

Uses shears on sheep and the like, or a bucket on a cow or goat.

### All sheep

```sk
loop all sheep within 20 blocks:
	if loop-value is not sheared:
		shear loop-value
collect items within 20 blocks
```

### A bucket of milk

```sk
milk nearest cow
```

## Tame

Type: Effect
Since: 0.2.0

```pattern
tame %entities% [with %item%]
```

Tames wolves with bones, cats with fish and parrots with seeds, until it worked or the bot runs out. Horses, donkeys and llamas are tamed by riding them, which can take a minute.

### A dog

```sk
tame nearest wolf
if it worked:
	say "Good dog!"
```

### A horse

```sk
tame nearest horse
ride nearest horse
```

## Ride and dismount

Type: Effect
Since: 0.2.0

```pattern
(ride|mount) %entity%
(dismount|get off)
```

Gets on a horse, boat, minecart or saddled pig, or off it again. The bot can't steer what it rides.

### A boat trip

```sk
ride nearest oak boat
wait 20 seconds
dismount
```

### With a check

```sk
ride nearest horse
if it failed:
	print failure reason
```

## Kill

Type: Effect
Since: 0.2.0

```pattern
kill %entities% [for up to %time%]
attack %entities% until it is dead
```

Fights a mob or player until it is dead. Gives up after 2 minutes unless you say otherwise.

### A zombie

```sk
hold best weapon
kill nearest zombie
```

### Everything around

```sk
kill all monsters within 12 blocks for up to 1 minute
collect items within 12 blocks
```

## Shoot

Type: Effect
Since: 0.2.0

```pattern
shoot [at] %entity%
```

Draws a bow and shoots one arrow, aimed for the distance. The bot walks closer if the target is over 30 blocks away. It doesn't check for walls in between, and moving targets are hard to hit.

### Three arrows

```sk
loop 3 times:
	shoot nearest skeleton
```

### From a distance

```sk
if distance to nearest creeper is greater than 5:
	shoot at nearest creeper
```

## Block with shield

Type: Effect
Since: 0.2.0

```pattern
block with shield for %time%
```

Holds up a shield. Moves it to the off hand first if needed. Look at the danger to be safe from it.

### Against a skeleton

```sk
look at nearest skeleton
block with shield for 3 seconds
```

### When hit

```sk
on damage:
	block with shield for 2 seconds
```

## Use held item for a while

Type: Effect
Since: 0.2.0

```pattern
use held item for %time%
```

Holds the right mouse button down with what is in the bot's hand, then lets go.

### Throw a trident

```sk
hold trident
look at nearest drowned
use held item for 1 second
```

### Look through a spyglass

```sk
hold spyglass
use held item for 5 seconds
```

## Item in slot

Type: Expression
Since: 0.2.0

```pattern
(item in slot|slot) %number% [of bot]
slot %number% of chest
```

What is in a slot. For the bot 0 to 8 are the hotbar and 9 to 35 the rest. The first slot of a chest is 0. Put sums in brackets.

### The first

```sk
print item in slot 0
```

### In a chest

```sk
open nearest chest
if slot 0 of chest is diamond:
	take slot 0 from chest
```

### Go through all

```sk
loop 36 times:
	print slot (loop-number - 1) of bot
```

## Slot of item

Type: Expression
Since: 0.2.0

```pattern
slot of %item%
bot's hotbar slot
```

The number of the slot an item is in, or of the hotbar slot the bot uses.

### Where is it

```sk
print slot of best weapon
```

### Remember it

```sk
set {_slot} to bot's hotbar slot
eat bread
select slot {_slot}
```

## Empty slots

Type: Expression
Since: 0.2.0

```pattern
(amount|number) of (empty|free) slots
```

How many of the bot's 36 slots are empty.

### Nearly full

```sk
if amount of empty slots is less than 3:
	drop all cobblestone
```

### Say it

```sk
say "I have %amount of empty slots% free slots"
```

## Durability

Type: Expression
Since: 0.2.0

```pattern
durability of %item%
max durability of %item%
damage value of %item%
```

How much use an item has left, how much it has when new, and how much is gone. Not set for items that don't wear out.

### Save a tool

```sk
if durability of bot's tool is less than 20:
	hold iron pickaxe
```

### In percent

```sk
set {_tool} to bot's held item
print "%round(durability of {_tool} / max durability of {_tool} * 100)%%% left"
```

## Enchantments

Type: Expression
Since: 0.2.0

```pattern
enchantments of %item%
enchantment level of %enchantment% on %item%
```

All enchantments of an item with their levels, or the level of one, which is 0 if it isn't on there.

### List them

```sk
loop enchantments of bot's held item:
	print loop-value
```

### A level

```sk
if enchantment level of sharpness on bot's held item is at least 3:
	say "This sword is good"
```

## Custom name and lore

Type: Expression
Since: 0.2.0

```pattern
custom name of %item/entity%
lore of %item%
```

The name given on an anvil or with a name tag, and the lines of text under an item. Servers use these for special items and menus.

### Find a menu button

```sk
open nearest chest
loop items in chest:
	if custom name of loop-value contains "Play":
		print "Found it: %loop-value%"
```

### Read the lore

```sk
print lore of bot's held item
```

### A mob with a name

```sk
if custom name of nearest cow is "Bessie":
	feed nearest cow
```

## Max stack size

Type: Expression
Since: 0.2.0

```pattern
max stack size of %item%
```

How many of an item fit in one slot.

### A full stack

```sk
set {_item} to item in slot 0
if amount of {_item} is at least max stack size of {_item}:
	print "At least one full stack"
```

### Print it

```sk
print max stack size of bot's held item
```

## Best tool and weapon

Type: Expression
Since: 0.2.0

```pattern
best tool for %block%
best weapon
```

The item the bot carries that breaks a block fastest, or that does the most damage over time. `best tool` isn't set if the bare hand is just as fast.

### Dig with it

```sk
hold best tool for stone
```

### Before a fight

```sk
hold best weapon
kill nearest zombie
```

### Is there one

```sk
if best tool for obsidian is not set:
	print "I need a pickaxe"
```

## Armour and hands

Type: Expression
Since: 0.2.0

```pattern
(helmet|chestplate|leggings|boots) of %entity%
armour of %entity%
held item of %entity%
off hand item of %entity%
```

What the bot, a mob or a player wears and holds.

### Look at a player

```sk
print "%nearest player% holds %held item of nearest player%"
```

### Check the bot

```sk
if bot's helmet is not set:
	wear any helmet
```

### Everything it wears

```sk
loop armour of nearest player:
	print loop-value
```

## Armour points

Type: Expression
Since: 0.2.0

```pattern
armour points of bot
```

How much armour the bot has on, from 0 to 20.

### Get dressed

```sk
if bot's armour points is less than 10:
	wear best armour
```

### Say it

```sk
print "Armour: %armour points of bot%"
```

## Sign text

Type: Expression
Since: 0.2.0

```pattern
lines of %block%
line %number% of %block%
```

What a sign says. If the back has text too, its lines are 5 to 8.

### Read it all

```sk
print lines of nearest sign
```

### Look for a shop

```sk
loop all signs within 20 blocks:
	if line 1 of loop-value contains "shop":
		go to loop-value
		exit loop
```

## Experience

Type: Expression
Since: 0.2.0

```pattern
bot's experience
bot's level progress
```

The bot's experience points, and how full the bar is, from 0 to 1.

### Points

```sk
print bot's experience
```

### How far to the next level

```sk
print "%round(bot's level progress * 100)%%% of the way"
```

## Saturation and absorption

Type: Expression
Since: 0.2.0

```pattern
bot's saturation
bot's absorption
```

How long the food will last before the bar drops, and the extra health from golden apples.

### Print both

```sk
print bot's saturation
print bot's absorption
```

### Before a fight

```sk
if bot's absorption is 0:
	eat golden apple
```

## Remaining air

Type: Expression
Since: 0.2.0

```pattern
bot's (remaining air|oxygen)
```

How long the bot can still stay under water, up to 15 seconds.

### Come up in time

```sk
every 1 second:
	if bot's remaining air is less than 5 seconds:
		go to {shore}
```

### Print it

```sk
print bot's remaining air
```

## Game mode

Type: Expression
Since: 0.2.0

```pattern
bot's gamemode
```

`survival`, `creative`, `adventure` or `spectator`.

### Check it

```sk
if bot's gamemode is not "survival":
	print "Nothing to do here"
	stop script
```

### Print it

```sk
print bot's gamemode
```

## Potion effects

Type: Expression
Since: 0.2.0

```pattern
bot's potion effects
```

The names of the effects the bot has, with their levels.

### List them

```sk
loop bot's potion effects:
	print loop-value
```

### How many

```sk
print size of bot's potion effects
```

## Target

Type: Expression
Since: 0.2.0

```pattern
bot's target
target of bot
```

The mob or block the bot looks at, if it is close enough to click.

### What is it

```sk
print bot's target
```

### Use it

```sk
look at nearest chest
if bot's target is chest:
	use bot's target
```

## Vehicle and passengers

Type: Expression
Since: 0.2.0

```pattern
vehicle of %entity%
passengers of %entity%
```

What someone rides, and who rides something.

### The bot

```sk
if bot's vehicle is horse:
	dismount
```

### Is the boat taken

```sk
if size of passengers of nearest oak boat is 0:
	ride nearest oak boat
```

## Owner

Type: Expression
Since: 0.2.0

```pattern
owner of %entity%
```

The name of the player a tamed mob belongs to, if they are online.

### Whose dog is this

```sk
print owner of nearest wolf
```

### Leave it alone

```sk
if owner of nearest wolf is set:
	print "This one has a home"
```

## Attacker

Type: Expression
Since: 0.2.0

```pattern
attacker
damage cause
```

Inside `on damage`: who hurt the bot, if it was a mob or player, and how, such as `mob attack`, `fall` or `lava`.

### Hit back

```sk
on damage:
	if attacker is set:
		attack attacker
```

### Write it down

```sk
on damage:
	print "Hurt by %damage cause%"
```

## Is baby or adult

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] (a baby|an adult)
```

If a mob is young or grown up.

### Only feed grown ones

```sk
loop all cows within 10 blocks:
	if loop-value is an adult:
		feed loop-value
```

### Look at it

```sk
if nearest zombie is a baby:
	print "Careful, those are fast"
```

## Is on fire

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] (on fire|burning)
```

If the bot, a mob or a player burns.

### Get out

```sk
if bot is on fire:
	go to nearest water
```

### Wait for the sun

```sk
if nearest zombie is burning:
	wait 5 seconds
```

## Is tamed

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] tamed
```

If a wolf, cat, horse or the like belongs to someone.

### Find a wild one

```sk
loop all wolves within 30 blocks:
	if loop-value is not tamed:
		tame loop-value
		exit loop
```

### A horse

```sk
if nearest horse is tamed:
	ride nearest horse
```

## Is hostile

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] hostile
%entity% is [not] a player
```

If something is a kind of mob that attacks players, or is a player.

### When something appears

```sk
on spawn:
	if event-entity is hostile:
		print "Watch out for the %event-entity%"
```

### Friend or foe

```sk
on player coming within 10 blocks:
	if event-entity is a player:
		say "Hi %event-player%"
```

## Is wearing

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] wearing %item%
```

If the bot, a mob or a player wears something.

### Dress first

```sk
if bot is not wearing any chestplate:
	wear best armour
```

### Look at a player

```sk
if nearest player is wearing elytra:
	say "Nice wings!"
```

## Is sneaking, sprinting or swimming

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] (sneaking|sprinting|swimming|gliding)
```

What the bot, a mob or a player is doing.

### Wait for a sign

```sk
wait until nearest player is sneaking for up to 1 minute
say "Got it"
```

### Keep up

```sk
if nearest player is sprinting:
	follow nearest player for 20 seconds
```

## Is sleeping

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] (sleeping|asleep)
%entity% is awake
```

If someone lies in a bed.

### The bot

```sk
sleep
wait until bot is awake for up to 1 minute
```

### Someone else

```sk
if nearest player is asleep:
	print "Sssh"
```

## Is sitting, riding or saddled

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] (sitting|riding|saddled)
```

If a tamed mob sits, if someone rides something, or if a horse has a saddle.

### A dog

```sk
if nearest wolf is sitting:
	use nearest wolf
```

### The bot

```sk
if bot is riding:
	dismount
```

### Ready to go

```sk
if nearest horse is saddled:
	ride nearest horse
```

## Is sheared or charged

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] (sheared|charged)
```

If a sheep has no wool, or a creeper was hit by lightning.

### Only those with wool

```sk
loop all sheep within 20 blocks:
	if loop-value is not sheared:
		shear loop-value
```

### Run

```sk
if nearest creeper is charged:
	go to {home}
```

## Is invisible or glowing

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] (invisible|glowing)
```

If a mob or player can't be seen, or has a glowing outline.

### Who is there

```sk
if nearest player is invisible:
	say "I know you are there"
```

### Marked mobs

```sk
loop all zombies within 30 blocks:
	if loop-value is glowing:
		kill loop-value
```

## Is enchanted

Type: Condition
Since: 0.2.0

```pattern
%item% is [not] enchanted [with %enchantment%]
```

If an item has any enchantment, or a certain one.

### Keep the good ones

```sk
loop bot's inventory:
	if loop-value is bow:
		if loop-value is not enchanted:
			drop loop-value
```

### Silk touch

```sk
if bot's held item is enchanted with silk touch:
	mine nearest glass
```

## Is damaged or edible

Type: Condition
Since: 0.2.0

```pattern
%item% is [not] (damaged|edible)
```

If an item has been used, or can be eaten.

### A new tool

```sk
if bot's held item is not damaged:
	print "Brand new"
```

### Eat what it holds

```sk
if bot's held item is edible:
	use held item
```

## Is fully grown

Type: Condition
Since: 0.2.0

```pattern
%block% is [not] (fully grown|ripe)
```

If a crop is ready to harvest.

### One plant

```sk
if nearest wheat is ripe:
	mine nearest wheat
```

### Help it grow

```sk
while nearest carrots is not fully grown:
	use bone meal on nearest carrots
	if it failed:
		exit loop
```

## Is open or turned on

Type: Condition
Since: 0.2.0

```pattern
%block% is [not] (open|closed)
%block% is [not] turned (on|off)
```

If a door, trapdoor, gate or barrel is open, or if a lever, button or lamp is on.

### A door

```sk
if nearest oak door is open:
	print "Someone left the door open"
```

### A lamp

```sk
if nearest redstone lamp is turned off:
	use nearest lever
```

## Has potion effect

Type: Condition
Since: 0.2.0

```pattern
bot (has|doesn't have) [potion] effect [of] %effect%
bot has any potion effect
```

If the bot has an effect.

### Before lava

```sk
if bot doesn't have potion effect fire resistance:
	print "Too dangerous"
	stop
```

### Cure it

```sk
if bot has potion effect poison:
	drink milk bucket
```

## Group of items or blocks

Type: Type
Since: 0.2.0

```pattern
any %group%
all %group%
%group%
```

A whole kind of thing at once, wherever an item or block can go. These also work without `any`: log, planks, wool, leaves, sapling, flower, crop, sword, pickaxe, axe, shovel, hoe, spear, helmet, chestplate, leggings, boots, armour, ore, door, trapdoor, fence, fence gate, button, sign, bed, boat, slab, stairs, dye, shulker box and food. With `any`, all other item and block tags of the game work too, such as `any coal` or `any fish`.

### Any tree

```sk
mine nearest log
```

### Tidy up

```sk
open nearest chest
put all ores in chest
put any dye in chest
close chest
```

### Any weapon

```sk
hold any sword
if bot is holding any sword:
	kill nearest zombie
```

### A tag of the game

```sk
if bot has any coal:
	smelt all raw iron with any coal
```
