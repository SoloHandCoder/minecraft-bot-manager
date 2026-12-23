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
	attack nearest monster within 6 blocks
```

## On death

Type: Event
Since: 0.1.1

```pattern
on [bot] (death|respawn):
```

Runs when the bot has died. The bot respawns by itself.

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
bot is [not] holding %item%
```

True if that item is in the bot's hand.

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
%place% is [not] within %number% [blocks] [(of|from|around) %place%]
%place% is [not] in [a] [horizontal|cube|cylinder] radius [of] %number% [blocks] [(of|around) %place%]
%place% is [not] (nearby|near %place%)
```

True if something is that close to the bot, or to the place you give. Near means within 16 blocks. The shapes are explained at "Shapes and heights".

### Monster warning

```sk
if nearest monster is within 10 blocks:
	say "Watch out!"
```

### In a radius

```sk
if any player is in radius 10 of bot:
	say "Hello there"
if nearest cow is nearby:
	print "There is a cow around here"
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

Takes an item in hand.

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

Walks to a chest, barrel or other container and opens it.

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
[the] (nearest|closest) %kinds% [[relative] to %place%] [%area%]
[the] (nearest|closest|furthest) %number% %kinds% [to %place%] [%area%]
```

The nearest block, mob, player, villager or dropped item. Looks 64 blocks away unless you say otherwise. Not set if there is none.

With a number it gives a list. Write `or` to look for several kinds at once. The nearest cow to a cow is another cow, not itself. For what can stand for an area, see "In radius".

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

### Several kinds, and near another place

```sk
mine nearest coal ore or iron ore
go to nearest chest to {home}
loop nearest 5 cows to bot:
	print distance to loop-cow
```

## All

Type: Expression
Since: 0.1.1

```pattern
all [the] %kind% [within %number% [blocks]]
all [[of] the] %kinds% [%area%]
```

Everything of a kind, nearest first. Looks 64 blocks away unless you say otherwise. `mobs` are all creatures except players, and `entities` are players, mobs, boats and the like, but not dropped items. For what can stand for an area, see "In radius".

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
loop-(mob|animal|ore|log|crop|location|distance|%block name%|%mob name%)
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

## In radius

Type: Expression
Since: 0.2.0

```pattern
[all [[of] the]] %kinds% (in|within) [a] radius [of] %number% [blocks] [(of|around|from) %place%]
[all [[of] the]] %kinds% within %number% [blocks] [(of|around|from) %place%]
[all [[of] the]] %kinds% in a %number% block radius [(of|around) %place%]
[all [[of] the]] %kinds% around %place% [in radius %number%]
nearby %kinds%
%kinds% (nearby|near %place%)
```

Everything of a kind around the bot, or around a place, mob or player, nearest first. A kind is `players`, `entities`, `mobs`, `monsters`, `animals`, `villagers`, `items`, `blocks` or the name of any block or mob. Join several with commas, `and` or `or`. `nearby` and `near` look 16 blocks away.

As in Skript, `blocks in radius 5` has the air in it too. `nearby blocks` and `solid blocks in radius 5` don't.

A bot only knows about what the server has sent it: mobs and players up to a few dozen blocks away, and the chunks around it. The bot itself is never in the list. Blocks can be looked for up to 128 blocks away and 50,000 at a time. If there are more, the line fails and says so.

### Greet everyone close by

```sk
loop all players in radius 10 of bot:
	send "Hi, you are at %loop-player's position%" to loop-player
```

### Look around something else

```sk
set {_target} to nearest villager
if amount of monsters within 15 blocks of {_target} is at least 1:
	say "The villager is in danger!"
```

### Several kinds at once

```sk
loop cows, pigs and sheep in radius 30 of bot:
	print "%loop-entity% is %distance to loop-entity% blocks away"
```

### Blocks around the bot

```sk
loop blocks in radius 3 of bot where [block input is not air]:
	print "%loop-block% at %loop-block's position%"
```

## Shapes and heights

Type: Expression
Since: 0.2.0

```pattern
%kinds% in [a] (radius|sphere) [of] %number% [(of|around) %place%]
%kinds% in [a] cube [radius] [of] %number% [(of|around) %place%]
%kinds% in [a] (horizontal radius|disc|circle) [of] %number% [(of|around) %place%]
%kinds% in [a] cylinder [radius] [of] %number% [(of|around) %place%]
%kinds% [%area%] between y %number% and %number%
%kinds% [%area%] (at|above|below) y %number%
```

Which part of the world to look through. A radius is round. A cube reaches the same number of blocks in every direction, corners too. A horizontal radius looks only at the same height as its middle, and a cylinder looks at every height. The y parts can follow any of them.

### Only where diamonds are

```sk
loop any diamond ore in cylinder radius 40 of bot between y -60 and -50:
	print loop-block's position
```

### The floor around the bot

```sk
set {_floor::*} to blocks in horizontal radius 2 of block below bot
print "The bot stands among %{_floor::*}%"
```

### Everything in a box

```sk
print amount of stone in cube radius 4 of bot
print amount of ores in radius 30 below y 0
```

## Nearest by number

Type: Expression
Since: 0.2.0

```pattern
[the] (1st|2nd|3rd|...) nearest %kinds% [to %place%] [%area%]
[the] (second|third|fourth|fifth) nearest %kinds% [to %place%] [%area%]
[the] (furthest|farthest) %kinds% [to %place%] [%area%]
%number% (nearest|closest|furthest) %kinds% [to %place%] [%area%]
```

Not the nearest, but the one after it, the one furthest away, or the first few.

### If the nearest chest is full

```sk
open 2nd nearest chest
put all cobblestone in chest
close chest
```

### Three trees

```sk
loop 3 nearest oak logs:
	mine loop-block
```

### Far away from the others

```sk
follow furthest player in radius 50 of bot for 1 minute
```

## Weakest and strongest

Type: Expression
Since: 0.2.0

```pattern
[the] (weakest|strongest) %kinds% [%area%]
[the] (lowest|highest) %kinds% [%area%]
```

The mob or player with the least or most health, or the thing lowest down or highest up.

### Finish off the weak

```sk
attack weakest monster in radius 8 of bot
```

### The top of a tree

```sk
print highest oak log in radius 10 of bot's y
```

## Visible, exposed and surface

Type: Expression
Since: 0.2.0

```pattern
[all [the]] visible %kinds% [%area%]
%kinds% [that] [the] bot can see [%area%]
%kinds% [%area%] in (view|sight)
[all [the]] exposed %blocks% [%area%]
[all [the]] surface %blocks% [%area%]
```

Visible things have nothing between them and the bot's eyes. Which way the bot faces makes no difference, and it sees through glass. Exposed blocks touch air on at least one side. Surface blocks have nothing but air above them. These words also work after `nearest`.

### Where are the players it can see?

```sk
set {places::*} to locations of all visible players in radius 50 of bot
loop {places::*}:
	print "Someone is at %loop-value%"
```

### Ore without digging

```sk
mine nearest exposed coal ore within 30 blocks
```

### Hide from monsters

```sk
if any monster is visible to bot:
	say "I can see a %nearest monster that bot can see%!"
```

## Is visible

Type: Condition
Since: 0.2.0

```pattern
%entity/block% is [not] visible [to bot]
%entity/block% is [not] in (view|sight)
```

True if nothing stands between the bot's eyes and a mob, player or block. Of a list, all have to be visible.

### Only fight what it sees

```sk
if nearest zombie is visible:
	attack nearest zombie
```

### Lost sight

```sk
if nearest player is not visible to bot:
	say "Where did you go?"
```

## Is looking at

Type: Condition
Since: 0.2.0

```pattern
%player% is [not] looking at (bot|%place%)
%players% [%area%] looking at (bot|%place%)
```

True if a player looks straight at the bot, or at a mob, block or place, with nothing in between. The second line gives a list of those who do. Mobs turn their heads without the server saying so clearly, so this is only reliable for players.

### Staring is rude

```sk
if nearest player is looking at bot:
	say "What are you looking at?"
```

### Everyone who watches

```sk
loop players in radius 20 of bot looking at bot:
	send "I see you" to loop-player
```

## Any, every and none

Type: Condition
Since: 0.2.0

```pattern
any %kind% [%area%] (is|has|...) ...
(every|each) %kind% [%area%] (is|has|...) ...
no %kind% [%area%] (is|has|...) ...
(any|all|none) of %list% (is|are|has|...) ...
(any|no) %kind% [%area%]
```

Checks each thing in a list. Any needs one for which it is true, every needs all of them, and none needs there to be nothing for which it is true. An empty list has none for which it is true, so every is false for it too.

### Somebody is close

```sk
if any player is in radius 10 of bot:
	stop moving
```

### All of a list

```sk
add 4, 8 and 15 to {scores::*}
if all of {scores::*} are more than 3:
	say "Well done everyone"
if none of {scores::*} is more than 20:
	say "Nobody got more than 20"
```

### Nobody around

```sk
if no player is in radius 30 of bot:
	stop script
```

## There is

Type: Condition
Since: 0.2.0

```pattern
there (is|are|isn't|aren't) [a|an|any|no] %kind% [%area%]
there (is|are) [at least|at most|more than|less than] %number% %kinds% [%area%]
[the] radius [of] %number% (of|around) %place% (contains|doesn't contain) [a|an|any|no] %kind%
```

Whether something is around. Looks 64 blocks away unless you say otherwise.

### Count monsters

```sk
if there are at least 3 monsters in radius 12 of bot:
	say "Too many of them, I'm leaving"
	go to {home}
```

### Wait for someone

```sk
wait until radius 10 of bot contains a player for up to 5 minutes
say "At last!"
```

### Water for the farm

```sk
if there is no water within 4 blocks of bot:
	say "Too dry here"
```

## Is a kind of thing

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] (a player|a monster|an animal|a mob) [or ...]
%block% is [not] (an ore|a log|ripe|fully grown)
```

Whether something belongs to a group.

### Leave players alone

```sk
loop entities in radius 5 of bot:
	if loop-entity is not a player:
		print "%loop-entity% isn't a player"
```

### Only harvest what is ready

```sk
loop all wheat within 10 blocks:
	if loop-block is fully grown:
		mine loop-block
```

## Filter

Type: Expression
Since: 0.2.0

```pattern
%list% (where|that match) \[%condition%\]
%list% (where|that match) (%condition%)
%list% whose %property% (is|contains|...) ...
%kinds% that (is|are|has|...) ...
```

Only the things in a list for which a condition is true. Inside the brackets `input` is the thing being looked at.

### Players by name

```sk
loop all players where [input's name contains "bot"]:
	print "%loop-player% may be a bot"
```

### Farmland with nothing on it

```sk
set {empty::*} to farmland in radius 10 of bot where [block above block input is air]
print "%amount of {empty::*}% places to plant"
```

### Hurt animals

```sk
print all cows whose health is less than 5
go to nearest villager that is within 20 blocks of {home}
```

### A list of numbers

```sk
add 3, 12 and 25 to {numbers::*}
print {numbers::*} where [input is more than 10]
```

## Input

Type: Expression
Since: 0.2.0

```pattern
[%type%] input
input index
```

The thing a filter is looking at, and its index in the list. In a filter over blocks, mobs or items you can also write just `block`, `entity` or `item`.

### Leave out some

```sk
loop {homes::*} where [input index is not "secret"]:
	print "%loop-index%: %loop-value%"
```

### Say what it is

```sk
print entities in radius 20 where [entity input is not a player]
```

## Except

Type: Expression
Since: 0.2.0

```pattern
%list% (except|excluding|other than) %things%
```

A list without some of the things in it. Give names of players, kinds of mobs or blocks, or a variable.

### Not the owner

```sk
follow nearest player except "Steve" for 1 minute
```

### Everything but dirt

```sk
loop nearby blocks except dirt, grass block and stone:
	print loop-block
```

## Sorted by

Type: Expression
Since: 0.2.0

```pattern
%list% sorted by distance [(to|from) %place%] [%order%]
%list% sorted by (health|name|height|amount) [%order%]
```

A list in another order. It goes from lowest to highest, or the other way round if you add `from highest to lowest`, `in descending order`, `furthest first` or `highest first`.

### Weakest first

```sk
loop monsters in radius 10 of bot sorted by health:
	attack loop-monster
```

### From the top down

```sk
loop oak logs in radius 6 of bot sorted by height from highest to lowest:
	print loop-block's y
```

### Closest to home

```sk
add 10, 64, 10 to {far::*}
loop all chests sorted by distance to {home}:
	print loop-block's position
```

## Properties of a list

Type: Expression
Since: 0.2.0

```pattern
(locations|positions|names|types|healths|amounts|jobs) of %list%
(location|name|type|health|...) of %list%
```

The same property of everything in a list, in the same order.

### Where everyone is

```sk
print locations of all players in radius 50 of bot
```

### Who is here

```sk
say "Hello %names of all players in radius 20 of bot%"
```

## Distances

Type: Expression
Since: 0.2.0

```pattern
distances (to|of) %list% [from %place%]
```

How far each thing in a list is from the bot, or from another place.

### To every cow

```sk
print distances to all cows
```

### From home

```sk
set {far::*} to distances of all players from {home}
print {far::*}
```

## Groups of blocks

Type: Type
Since: 0.2.0

```pattern
ores|logs|leaves|planks|wool|beds|doors|signs|saplings|flowers|...
any %block%
containers
crops
(ripe|fully grown) %crop%
(water|lava) sources
```

Blocks that belong together. The last part of a block's name stands for all blocks that end like that, so `ores` are all kinds of ore and `beds` are beds of every colour. `any diamond ore` is also the one in deepslate. Containers are chests, barrels, hoppers and shulker boxes. Sources are water or lava that doesn't flow, which is what a bucket needs.

### Any ore

```sk
mine nearest ore within 20 blocks
```

### Harvest a field

```sk
loop ripe crops in radius 15 of bot:
	mine loop-block
collect items
```

### Water for a bucket

```sk
go to nearest water source
```

## Vein and tree

Type: Expression
Since: 0.2.0

```pattern
[the] vein (of|at) %block%
[the] [whole] tree (at|of) %block%
[all [the]] (blocks connected to|connected blocks of) %block%
```

All blocks of the same kind that touch each other, starting from one of them. Corners count too. A vein also has the same ore in deepslate. A tree is its logs, from the bottom up, and has to start at a log. This stops at 1024 blocks.

### A whole vein

```sk
set {vein::*} to vein of nearest coal ore
loop {vein::*}:
	mine loop-value
```

### Cut down a tree

```sk
mine whole tree at nearest log
collect items
```

### How big is it?

```sk
print amount of blocks connected to nearest clay
```

## Free spot

Type: Expression
Since: 0.2.0

```pattern
[the] nearest (free spot|place to stand) [to %place%] [%area%]
[all [the]] (free spots|places to stand) [%area%]
```

Places where a bot fits: air for its feet and its head, with something to stand on.

### Next to a chest

```sk
go to nearest free spot to nearest chest
```

### Somewhere to go

```sk
go to random element of free spots in radius 10 of bot
```
