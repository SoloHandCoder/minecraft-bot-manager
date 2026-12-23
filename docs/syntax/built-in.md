# Built in

The syntax that comes with the app.

## On start

Type: Event
Since: 0.1.2

```pattern
on (start|script start|run|load):
```

Runs once, when you press Run. Lines outside any event run at the start too.

Values:

- `event-world`: the world the bot is in, such as `overworld` or `the nether`
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
Since: 0.1.2

```pattern
on (chat|chat message|message):
```

Runs when another player sends a message. The bot doesn't react to its own messages or to announcements from the server.

Values:

- `event-player`: the name of the player who sent it. You can go to them, follow them or look at them. Also `player`
- `event-message`: what they said, as text. Also `message`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
Since: 0.1.2

```pattern
on [player] join:
```

Runs when someone joins the server.

Values:

- `event-player`: the name of the player who joined. Also `player`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
Since: 0.1.2

```pattern
on [player] (quit|leave):
```

Runs when someone leaves the server.

Values:

- `event-player`: the name of the player who left. Also `player`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
Since: 0.1.2

```pattern
on [bot] damage:
```

Runs when the bot loses health.

Values:

- `event-damage`: how much health it lost, as a number. Two is one heart. Also `damage`
- `event-attacker`: the mob or player who did it, if any. Also `attacker`
- `event-cause`: how it happened, such as `mob attack`, `fall` or `lava`. Also `damage cause`
- `event-world`: the world the bot is in, such as `overworld` or `the nether`
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
Since: 0.1.2

```pattern
on [bot] death:
```

Runs when the bot has died. The bot respawns by itself, see On respawn.

Values:

- `event-world`: the world the bot is in, such as `overworld` or `the nether`
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
Since: 0.1.2

```pattern
every [%number%] (tick|second|minute|hour)[s]:
```

Runs at the start, then again and again. The wait begins when the lines inside are done.

Values:

- `event-world`: the world the bot is in, such as `overworld` or `the nether`
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
	set {friends::*} to "Steve" and "Alex"

on chat:
	{friends::*} contains event-player
	say "Yes, friend?"
```

## Is set

Type: Condition
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

```pattern
stop (moving|walking|following|digging|mining)
```

Ends any walking, following, jumping or digging, also when another event started it.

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
Since: 0.1.2

```pattern
(look|face) [at] %place%
```

Turns to face something. See also Look in a direction.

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

```pattern
add %value% to %variable%
(remove|subtract) %value% from %variable%
remove (all|every) %value% from %list variable%
increase %variable% by %value%
(decrease|reduce) %variable% by %value%
```

Changes a number, a length of time or a date, or puts things in a list and takes them out. `remove` takes a thing out of a list once, `remove all` as often as it is there. What you add to a list gets the first free number.

### Count

```sk
add 1 to {visits}
remove 5 from {visits}
```

### A list

```sk
set {friends::*} to "Steve" and "Alex"
add "Kim" to {friends::*}
remove "Alex" from {friends::*}
print {friends::*}
```

## Delete variable

Type: Effect
Since: 0.1.2

```pattern
(delete|clear) %variable%[, %variable% ...]
```

Forgets a variable or a whole list. Deleting `{a}` leaves the list `{a::*}` alone, and the other way round.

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

```pattern
(exit|stop) [the] loop
(exit|stop) (%number%|all) loops
(exit|stop) [the|%number%|all] (section|sections)
(exit|stop) [the|%number%|all] (conditional|conditionals)
```

Leaves a loop early, or several that are inside each other. A section is anything with lines below it; a conditional is an `if`.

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

### Two loops at once

```sk
loop 5 times:
	loop all chests within 10 blocks:
		open loop-block
		if amount of diamonds in chest is at least 1:
			exit 2 loops
```

## Continue

Type: Effect
Since: 0.1.2

```pattern
continue [[the] loop]
continue [the] %number%(st|nd|rd|th) loop
```

Skips to the next round of a loop. With loops inside each other, the 1st is the outermost.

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

```pattern
(size|amount|number) of %list%
```

How many things are in a list.

### A variable

```sk
set {list::*} to "a" and "b"
print size of {list::*}
```

### Mobs

```sk
print size of all sheep within 20 blocks
```

## Random

Type: Expression
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

```pattern
(uppercase|lowercase|length|character count) of %text%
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
Since: 0.1.2

```pattern
loop-(value|index|number)
loop-(block|player|item|entity|villager|monster|trade)
loop-(mob|animal|ore|log|crop|location|distance|%block name%|%mob name%)
loop-(value|index|block|...)-%number%
loop-(counter|iteration)[-%number%]
(previous|next) loop-value
```

The current thing in a loop, and its place in the list. After looping a kind of thing you can use its name, such as `loop-block`. When loops are inside each other the innermost is meant; `loop-value-1` is from the outermost, `loop-value-2` from the one in it. `loop-counter` counts the rounds from 1.

### A list

```sk
set {colours::*} to "red", "green" and "blue"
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
Since: 0.1.2

```pattern
{name}
{_name}
{-name}
{list::*}
{list::%value%}
```

Works like in Skript. Capital letters in names don't matter.

`{name}` is shared by all scripts and all bots, and is still there after the app has been closed. `{_name}`, with a `_`, belongs only to the event, command or function it is in. `{-name}` is shared but forgotten when the app closes.

`{list::*}` is a list and `{list::1}` is one thing in it. Things can also have names, as in `{homes::steve}`, and hold lists of their own, as in `{homes::steve::*}`. `{list}` and `{list::*}` are separate variables.

Several bots that each need their own value can use their name: `{home::%bot's name%}`.

Saved are numbers, texts, true or false, lengths of time, dates, places, items, trades and blocks with their place. A player is saved as their name. Other mobs and dropped items are forgotten when the app closes. All of it together can be about 50 MB.

### Kept for next time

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

### One per bot

```sk
on start:
	if {starts::%bot's name%} is not set:
		say "This is my first time here"
	add 1 to {starts::%bot's name%}
```

### One per player

```sk
on chat:
	add 1 to {points::%event-player%}
	say "%event-player% has %{points::%event-player%}% points"
```

## Arithmetic

Type: Expression
Since: 0.1.2

```pattern
%number% (+|-|*|/|^) %number%
```

Works out a sum. Use brackets to group. A `+` between texts joins them. Lengths of time and dates work too.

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

```pattern
%number% (tick|second|minute|hour|day|week|month|year)[s]
%number% minute[s] and %number% second[s]
```

A length of time. There are 20 ticks in a second. It can be kept in a variable, compared, added to another or to a date, and shown in a text. `minutes of {_time}` gives it as a number of whole minutes, and so on for the other units.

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

### Add up

```sk
set {_time} to 1 minute and 30 seconds
add 45 seconds to {_time}
print "%{_time}%, or %seconds of {_time}% seconds"
```

## Place

Type: Type
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

```pattern
round(%number%[, %number%])
floor(%number%)
(ceil|ceiling)(%number%)
rounded [up|down] %number%
```

Turns a number into a whole one: the nearest, the one below or the one above. The second number of `round` is how many decimal places to keep.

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
Since: 0.1.2

```pattern
min(%numbers%)
max(%numbers%)
```

The smallest or the largest of some numbers or a list.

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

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
Since: 0.1.2

```pattern
if %condition%:
else if %condition%:
else:
if %condition%: <effect>
%condition%:
```

Runs the lines below it only when something is true. A condition on a line of its own, without `if` or `:`, skips the rest of the section it is in unless it is true. Directly in an event that ends the event; in a loop it goes on with the next round.

### Three ways

```sk
if bot's health is 20:
	say "Perfect"
else if bot's health is at least 10:
	say "Fine"
else:
	say "Help!"
```

### On one line

```sk
if bot's food is less than 15: eat bread
else: print "Not hungry"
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
Since: 0.1.2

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
Since: 0.1.2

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
set {jobs::*} to "dig" and "rest"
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
Since: 0.1.2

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
Since: 0.1.2

```pattern
[local] function <name>([<name>[: <type>] [= %value%], ...]) [:: <type>]:
```

Gives a name to lines you use more than once. Every script can use it, not only the one it is in, also when that one is not running. With `local` before it, only its own script can.

If two scripts have a function with the same name, others have to know which one you mean, so give one another name or make it local. A script always uses its own first. A running script keeps the functions as they were when it started.

`return` ends the function and gives a value back. The type after `::` is optional; with one, giving back something else is a mistake, and a plural type gives back a list.

The values you pass arrive as local variables. The types are optional; with one, passing something else is a mistake. A plural type, such as `numbers`, takes a list, which arrives as `{_name::*}`. A value after `=` is used when nothing is passed.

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

### Only for this script

```sk
local function is_safe(place: location) :: boolean:
	if light level at {_place} > 7:
		return true
	return false

on start:
	if is_safe(bot's position) is true:
		print "No monsters can spawn here."
```

### Give a list back

```sk
function big_ones(numbers: numbers) :: numbers:
	loop {_numbers::*}:
		if loop-value > 10:
			add loop-value to {_big::*}
	return {_big::*}

on start:
	set {_found::*} to big_ones((4, 25 and 60))
	print "%size of {_found::*}% are big: %{_found::*}%"
```

### Give a value back

```sk
function middle(a: number, b: number) :: number:
	return ({_a} + {_b}) / 2

on start:
	print middle(4, 10)
```

### A list and a default

```sk
function store_all(items: texts, away: number = 20):
	open nearest chest within {_away} blocks
	loop {_items::*}:
		put all loop-value in chest
	close chest

on start:
	set {_junk::*} to "dirt", "gravel" and "cobblestone"
	store_all({_junk::*})
	store_all({_junk::*}, 50)
```

## Options

Type: Structure
Since: 0.1.2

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
Since: 0.1.2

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
set {scores::*} to 4, 8 and 15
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
set {numbers::*} to 3, 12 and 25
print {numbers::*} where [input is more than 10]
```

## Input

Type: Expression
Since: 0.2.0

```pattern
[%type%] input
input index
```

The thing a filter, or a `sort`, `transform` or `mapped`, is looking at, and its index in the list. In a filter over blocks, mobs or items you can also write just `block`, `entity` or `item`.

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
%list% (except|excluding|not including|other than) %things%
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

## Starts or ends with

Type: Condition
Since: 0.2.0

```pattern
%text% (starts|start) with %text%
%text% (ends|end) with %text%
%text% (doesn't|does not) (start|end) with %text%
```

Looks at how a text begins or ends. Capital letters don't matter.

### Messages for the bot

```sk
on chat:
	event-message starts with "bot,"
	say "You called?"
```

### Questions

```sk
on chat:
	if event-message ends with "?":
		say "Good question"
```

## Is between

Type: Condition
Since: 0.2.0

```pattern
%value% (is|are) between %value% and %value%
%value% (isn't|is not|aren't|are not) between %value% and %value%
```

Compares numbers, lengths of time or dates. The ends count too, and may be in any order.

### Height

```sk
if bot's y is between 5 and 16:
	print "Good height for diamonds"
```

### A number from chat

```sk
on chat:
	set {_n} to event-message parsed as integer
	if {_n} is not between 1 and 64:
		stop
	drop {_n} dirt
```

## Is in list

Type: Condition
Since: 0.2.0

```pattern
%value% (is|are) in %list/text%
%value% (isn't|is not|aren't|are not) in %list/text%
%value% (is|are) [not] (any|one) of %list%
```

True if a list has the thing in it, or a text has the other text in it. If you ask about several things at once with `in`, all of them have to be there.

### Only friends

```sk
on start:
	set {friends::*} to "Steve" and "Alex"

on chat:
	event-player is in {friends::*}
	say "Hello friend"
```

### One of several

```sk
if block below bot is any of dirt, grass block and sand:
	print "Soft ground"
```

## Was more or less than ago

Type: Condition
Since: 0.2.0

```pattern
%date% (was|were) [not] (more|less) than %time% [ago]
%date% is [not] (before|after) %date%
```

Compares a date you kept with the current time or with another date.

### Once a minute

```sk
on chat:
	if {_none} is set:
		stop
	if {hello::%event-player%} was less than 1 minute ago:
		stop
	set {hello::%event-player%} to now
	say "Hello %event-player%"
```

### Later than

```sk
set {_end} to 5 minutes from now
while now is before {_end}:
	mine nearest cobblestone
	wait 1 second
```

## Replace in text

Type: Effect
Since: 0.2.0

```pattern
replace [all|every|[the] first] %texts% in %variable% with %text% [with case sensitivity]
replace [all|every|[the] first] %texts% with %text% in %variable% [with case sensitivity]
```

Changes parts of a text in a variable, or of every text in a list. Capital letters only matter if you ask for it.

### Clean up a message

```sk
on chat:
	set {_text} to event-message
	replace all "," and "!" in {_text} with ""
	print {_text}
```

### Only the first

```sk
set {_text} to "one one"
replace the first "one" in {_text} with "two"
print {_text}
```

## Sort list

Type: Effect
Since: 0.2.0

```pattern
sort %list variable% [in (ascending|descending) order] [(by|based on) %value%]
```

Puts a list in order: numbers by size and texts by letter. After `by`, `input` stands for each thing.

### Highest first

```sk
set {_scores::*} to 5, 12 and 8
sort {_scores::*} in descending order
print {_scores::*}
```

### By length

```sk
set {_names::*} to "Alexander", "Kim" and "Steve"
sort {_names::*} by length of input
print {_names::*}
```

## Change each in list

Type: Effect
Since: 0.2.0

```pattern
(transform|map) %list variable% (using|with) %value%
```

Replaces each thing in a list with something worked out from it. `input` stands for the thing and `input index` for its place in the list.

### Double

```sk
set {_n::*} to 1, 2 and 3
transform {_n::*} using input * 2
print {_n::*}
```

### Tidy names

```sk
set {_names::*} to "  steve", "alex "
transform {_names::*} using trimmed input
print join {_names::*} with "/"
```

## Effect with condition

Type: Effect
Since: 0.2.0

```pattern
%effect% if %condition%
```

Does something only if the condition behind it is true.

### Eat when hungry

```sk
every 10 seconds:
	eat bread if bot's food is less than 15
```

### Leave a loop

```sk
loop 64 times:
	mine nearest coal ore
	exit loop if bot's health is less than 10
```

## Sorted, reversed and shuffled

Type: Expression
Since: 0.2.0

```pattern
sorted %list%
alphabetically sorted %list%
reversed %list%
shuffled %list%
```

The same list in another order. The list itself stays as it is.

### In order

```sk
set {_n::*} to 3, 1 and 2
print sorted {_n::*}
print reversed sorted {_n::*}
```

### A different round each time

```sk
loop shuffled ("oak log", "birch log" and "spruce log"):
	print "Next: %loop-value%"
```

## Element of list

Type: Expression
Since: 0.2.0

```pattern
[the] (first|last) element (of|from|out of) %list%
[the] (first|last) %number% elements (of|from|out of) %list%
[the] %number%(st|nd|rd|th) [last] element (of|from|out of) %list%
elements (from|between) %number% (to|and) %number% (of|from|out of) %list%
%number% random [distinct] elements (of|from|out of) %list%
```

Picks something out of a list. Not set if there is no such element. `distinct` never picks the same one twice.

### First and last

```sk
set {_queue::*} to "Steve", "Alex" and "Kim"
print first element of {_queue::*}
print 2nd element of {_queue::*}
print last 2 elements of {_queue::*}
```

### Pick a team

```sk
on chat:
	event-message is "teams"
	set {_all::*} to "Steve", "Alex", "Kim" and "Sam"
	say "Team 1: %2 random distinct elements of {_all::*}%"
```

## Indexes of list

Type: Expression
Since: 0.2.0

```pattern
[all [[of] the]] (indices|indexes) of %list% [in (ascending|descending) order]
sorted (indices|indexes) of %list% [in (ascending|descending) order]
```

The names or numbers under which the things in a list are kept. With an order, they are sorted by the things.

### Who has a home

```sk
set {homes::steve} to bot's position
print "Homes: %indices of {homes::*}%"
```

### Best players

```sk
set {points::steve} to 5
set {points::alex} to 9
set {_best::*} to sorted indices of {points::*} in descending order
print "Winner: %{_best::1}%"
```

## Position in text or list

Type: Expression
Since: 0.2.0

```pattern
[the] [first|last] (index|position) of [value] %value% in %text/list%
[all [the]] (indices|indexes|positions) of [value] %value% in %text/list%
```

Where something is: which character of a text, counted from 1, or its index in a list. Not set if it isn't there.

### In a text

```sk
set {_i} to index of ":" in "ore: diamond"
print {_i}
```

### In a list

```sk
set {_jobs::*} to "dig", "sell" and "rest"
print "Rest is number %index of "rest" in {_jobs::*}%"
```

## Join

Type: Expression
Since: 0.2.0

```pattern
(join|concat|concatenate) %list% [(with|using|by) [[the] delimiter] %text%]
```

Makes one text out of a list, with something between the parts.

### With commas

```sk
set {_names::*} to "Steve", "Alex" and "Kim"
say join {_names::*} with ", "
```

### Everything the bot has

```sk
print join bot's inventory with " | "
```

## Split

Type: Expression
Since: 0.2.0

```pattern
split %text% (at|using|by) [[the] delimiter] %text% [with case sensitivity] [without [the] trailing [empty] text]
%text% split (at|using|by) [[the] delimiter] %text%
```

Cuts a text into a list.

### At commas

```sk
set {_parts::*} to split "dig,sell,rest" at ","
loop {_parts::*}:
	print loop-value
```

### Letters

```sk
print size of (split "hello" at "")
```

## Words and arguments of a text

Type: Expression
Since: 0.2.0

```pattern
[all [the]] (words|arguments|args) of %text%
[the] (word|argument|arg) %number% of %text%
[the] (first|last|%number%(st|nd|rd|th)) (word|argument) of %text%
[the] (first|last) %number% (words|arguments) of %text%
```

The words of a text, split at spaces. A word that isn't there is not set.

### An order in chat

```sk
on chat:
	first word of event-message is "drop"
	set {_n} to argument 2 of event-message parsed as integer
	if {_n} is not set:
		say "Drop how many?"
		stop
	drop {_n} dirt
```

### Each word

```sk
loop words of "go dig rest":
	print "%loop-index%: %loop-value%"
```

## Mapped

Type: Expression
Since: 0.2.0

```pattern
%list% (mapped|transformed) (using|with) \[%value%\]
```

A list with each thing replaced by something worked out from it. `input` stands for the thing and `input index` for its place in the list.

### Add something

```sk
set {_names::*} to "steve" and "alex"
print {_names::*} mapped using ["%input index%. %input%"]
```

### Types of monsters nearby

```sk
print all monsters within 20 blocks mapped using [input's type]
```

## Integers and numbers in a range

Type: Expression
Since: 0.2.0

```pattern
[all] (integers|numbers) (from|between) %number% (to|and) %number%
```

A list that counts from one number to another, up or down.

### Count

```sk
loop integers from 1 to 5:
	print loop-value
```

### Count down

```sk
loop integers from 3 to 1:
	say loop-value
	wait 1 second
say "Go!"
```

## Keyed list

Type: Expression
Since: 0.2.0

```pattern
(keyed|indexed) %list%
```

Copying a list numbers its things anew from 1, also when passing it to a function. This keeps the names they have.

### Keep the names

```sk
set {_prices::bread} to 2
set {_prices::apple} to 1
set {_copy::*} to keyed {_prices::*}
print {_copy::bread}
```

### Without it

```sk
set {_prices::bread} to 2
set {_copy::*} to {_prices::*}
print {_copy::1}
```

## Recursive size

Type: Expression
Since: 0.2.0

```pattern
recursive (size|amount|number) of %list variable%
```

How many things are in a list and in all lists inside it.

### Everything below a name

```sk
set {_home::steve::1} to "bed"
set {_home::steve::2} to "farm"
set {_home::alex::1} to "tower"
print recursive size of {_home::*}
```

### Compared with the plain size

```sk
set {_a::x} to 1
set {_a::x::y} to 2
print "%size of {_a::*}% and %recursive size of {_a::*}%"
```

## Part of text

Type: Expression
Since: 0.2.0

```pattern
[the] (first|last) [%number%] (character|characters) of %text%
[the] characters [from] %number% (to|and) %number% of %text%
[the] (character %number%|%number%(st|nd|rd|th) character|character at %number%) of %text%
[the] characters at %numbers% of %text%
[the] (part|substring|subtext) of %text% (between|from) [(character|characters|index)] %number% (and|to) %number%
```

A piece of a text. Characters are counted from 1.

### What follows a word

```sk
on chat:
	event-message starts with "say "
	say part of event-message between 5 and 100
```

### Start and end

```sk
print first 3 characters of "diamond"
print last character of "diamond"
print characters 2 to 5 of "diamond"
```

## Case of text

Type: Expression
Since: 0.2.0

```pattern
%text% in (upper|lower|[lenient|strict] (proper|title)) case
(uppercase|lowercase|proper case|title case|capitalised) %text%
```

Changes the capital letters. Proper case starts every word with one; `strict` also makes the other letters small.

### A tidy name

```sk
print "diamond PICKAXE" in strict proper case
```

### Shout

```sk
on chat:
	say event-message in upper case
```

## Trimmed

Type: Expression
Since: 0.2.0

```pattern
trimmed %text%
```

A text without the spaces at its start and end.

### Clean input

```sk
on chat:
	set {_text} to trimmed event-message
	print "[%{_text}%]"
```

### After a colon

```sk
set {_parts::*} to split "ore: iron" at ":"
print trimmed {_parts::2}
```

## Repeated

Type: Expression
Since: 0.2.0

```pattern
%text% repeated %number% times
```

The same text several times in a row.

### A line

```sk
print "-" repeated 20 times
```

### A health bar

```sk
print "|" repeated bot's health times
```

## Parsed as

Type: Expression
Since: 0.2.0

```pattern
%text% parsed as [a|an] (integer|number|boolean|time span|date|location|player|item|block|mob|text)
%text% parsed as "text with %type% in it"
```

Reads a value out of a text. It is not set when the text isn't that. In the second form each type between percent signs is something to read, and the result is a list of them. That list is empty when the text doesn't fit.

### A number from chat

```sk
on chat:
	set {_n} to event-message parsed as integer
	if {_n} is not set:
		say "That's not a whole number"
	else:
		say "Twice that is %{_n} * 2%"
```

### A whole sentence

```sk
on chat:
	set {_order::*} to event-message parsed as "give me %integer% %item%"
	if {_order::*} is empty:
		stop
	drop {_order::1} of {_order::2}
```

### Yes or no

```sk
on chat:
	set {_answer} to event-message parsed as boolean
	if {_answer} is true:
		say "Great"
```

## Otherwise

Type: Expression
Since: 0.2.0

```pattern
%value% otherwise %value%
%value% ? %value%
```

The first value, or the second if the first is not set.

### A default

```sk
set {_name} to {nickname} otherwise "nobody"
print {_name}
```

### In a text

```sk
on chat:
	say "You have %{points::%event-player%} ? 0% points"
```

## If else value

Type: Expression
Since: 0.2.0

```pattern
%value% if %condition%[,] (else|otherwise) %value%
```

One of two values, depending on a condition.

### Day or night words

```sk
print "hurt" if bot's health < 20 else "fine"
```

### Singular and plural

```sk
set {_n} to amount of diamonds
say "I have %{_n}% %"diamond" if {_n} is 1 else "diamonds"%"
```

## Whether

Type: Expression
Since: 0.2.0

```pattern
whether %condition%
```

A condition as true or false, to keep it for later.

### Remember it

```sk
set {_hungry} to whether bot's food is less than 15
print "Hungry: %{_hungry}%"
```

### Pass it on

```sk
function report(safe: boolean):
	print "Safe" if {_safe} is true else "Danger"

report(whether bot's health is greater than 10)
```

## Now

Type: Expression
Since: 0.2.0

```pattern
now
[the] unix timestamp [of %date%]
[the] unix date of %number%
```

The current date and time. A unix timestamp is the number of seconds since 1970.

### How long it took

```sk
set {_start} to now
mine nearest oak log
print "That took %time since {_start}%"
```

### As a number

```sk
print unix timestamp
print unix date of 1700000000
```

## Time since and until

Type: Expression
Since: 0.2.0

```pattern
[the] time since %date%
[the] time (until|remaining until) %date%
%time% (ago|in the past|before %date%)
%time% (later|from now|in the future|after %date%)
[the] difference between %value% and %value%
```

Goes from dates to lengths of time and back. `time until` is 0 seconds when the date has passed.

### When was the last visit

```sk
on player join:
	if {seen::%event-player%} is set:
		say "Welcome back after %time since {seen::%event-player%}%"
	set {seen::%event-player%} to now
```

### A deadline

```sk
set {_end} to 10 seconds from now
while now is before {_end}:
	print time until {_end}
	wait 2 seconds
```

## Formatted date

Type: Expression
Since: 0.2.0

```pattern
%date% formatted [human-readable] [(as|with) %text%]
formatted [human-readable] %date% [(as|with) %text%]
```

A date as text. In the format `yyyy` is the year, `MM` the month, `dd` the day, `HH` the hour, `mm` the minute and `ss` the second. Put other words between single quotes.

### The time

```sk
on chat:
	event-message is "time"
	say "It's %now formatted as "HH:mm"% here"
```

### Date and time

```sk
print now formatted
print now formatted as "dd.MM.yyyy 'at' HH:mm"
```

## Command arguments

Type: Expression
Since: 0.2.0

```pattern
[the] (arg|argument)[-| ]%number%
[the] (first|last|%number%(st|nd|rd|th)) argument
[the] <type> argument
[all [the]] (arguments|args)
```

What was written after a command. Only inside `command`. One that was left out is not set.

### By number

```sk
command /repeat <integer> <text>:
	trigger:
		loop arg-1 times:
			say arg-2
			wait 1 second
```

### By type

```sk
command /double <number>:
	trigger:
		say number argument * 2
```

## Sine, cosine and others

Type: Function
Since: 0.2.0

```pattern
(sin|cos|tan)(%number%)
(asin|acos|atan)(%number%)
atan2(%number%, %number%)
```

Angles are in degrees. `atan2` takes x first and then y.

### Walk in a circle

```sk
set {_x} to bot's x
set {_z} to bot's z
loop 8 times:
	set {_angle} to loop-number * 45
	go to location({_x} + 5 * cos({_angle}), bot's y, {_z} + 5 * sin({_angle}))
```

### An angle

```sk
print round(atan2(3, 4), 1)
```

## Logarithm and powers of e

Type: Function
Since: 0.2.0

```pattern
ln(%number%)
log(%number%[, %number%])
exp(%number%)
```

`log` uses base 10 unless you give another as the second number. `ln` uses e, and `exp` is the other way round.

### How often to double

```sk
print log(64, 2)
```

### There and back

```sk
print round(ln(exp(3)))
```

## Sum and product

Type: Function
Since: 0.2.0

```pattern
sum(%numbers%)
product(%numbers%)
```

Adds or multiplies numbers or a whole list.

### A list

```sk
set {_n::*} to 5, 10 and 20
print "%sum({_n::*})% in all, %sum({_n::*}) / size of {_n::*}% on average"
```

### Written out

```sk
print product(2, 3, 4)
```

## Clamp

Type: Function
Since: 0.2.0

```pattern
clamp(%numbers%, %number%, %number%)
```

Keeps a number, or each in a list, between a smallest and a largest one.

### At most a stack

```sk
on chat:
	set {_n} to event-message parsed as number
	if {_n} is set:
		drop clamp({_n}, 1, 64) dirt
```

### Several

```sk
set {_n::*} to -5, 5 and 50
print clamp({_n::*}, 0, 10)
```

## Date

Type: Function
Since: 0.2.0

```pattern
date(%number%, %number%, %number%[, %number%[, %number%[, %number%[, %number%]]]])
```

A date from the year, month and day, and if you want the hour, minute, second and millisecond.

### Days until

```sk
print "%days of time until date(2030, 1, 1)% days until 2030"
```

### With a time

```sk
print date(2030, 1, 1, 18, 30) formatted as "HH:mm"
```

## Number and text helpers

Type: Function
Since: 0.2.0

```pattern
formatNumber(%number%)
toBase(%number%, %number%)
fromBase(%text%, %number%)
calcExperience(%number%)
concat(%values%)
```

`formatNumber` puts a comma after each thousand. `toBase` and `fromBase` write and read numbers in another base. `calcExperience` is the experience needed for a level, counted from 0. `concat` makes one text of everything.

### Large numbers

```sk
print formatNumber(1234567)
```

### Other bases

```sk
print toBase(255, 16)
print fromBase("ff", 16)
```

### Experience for level 30

```sk
print calcExperience(30)
```

## If any and if all

Type: Section
Since: 0.2.0

```pattern
[else] if (any|at least one) [of]:
[else] if [all]:
then [run]:
```

Several conditions, one on each line. The lines below `then` run if any of them is true, or if all are.

### Any

```sk
if any:
	bot's health is less than 6
	bot's food is less than 4
then:
	say "I'm in trouble"
else:
	say "All good"
```

### All

```sk
if all:
	bot has diamond pickaxe
	bot has room
	nearest diamond ore exists
then:
	mine nearest diamond ore
```

## Do while

Type: Section
Since: 0.2.0

```pattern
do while %condition%:
```

Like `while`, but the lines run once before the condition is looked at.

### At least once

```sk
do while bot has room:
	mine nearest cobblestone
	exit loop if it failed
```

### Try until it works

```sk
set {_tries} to 0
do while {_tries} < 5:
	add 1 to {_tries}
	go to nearest chest
	exit loop if it worked
```

## For each

Type: Section
Since: 0.2.0

```pattern
(for [each]|loop) [value] %variable% in %list%:
(for [each]|loop) (index|key) %variable% in %list%:
(for [each]|loop) [index|key] %variable%(,| and) [value] %variable% in %list%:
```

Loops a list and puts each thing in a variable of your own. With two variables the first gets the index.

### One variable

```sk
for each {_chest} in all chests within 10 blocks:
	open {_chest}
	put everything in chest
	close chest
```

### Index and thing

```sk
set {points::steve} to 5
set {points::alex} to 9
for each {_who}, {_points} in {points::*}:
	print "%{_who}% has %{_points}%"
```

## Default variables

Type: Structure
Since: 0.2.0

```pattern
variables:
	{<name>} = %value%
```

Gives variables a value if they don't have one yet. A name can have types between percent signs, such as `{money::%player%}`; that is what such a variable is until it is set. Works for `{name}` and `{-name}`, not for `{_name}`.

### Settings that are kept

```sk
variables:
	{visits} = 0

on start:
	add 1 to {visits}
	print "Started %{visits}% times"
```

### For each player

```sk
variables:
	{money::%player%} = 100

on chat:
	event-message is "money"
	say "%event-player% has %{money::%event-player%}% coins"
```

## Command

Type: Structure
Since: 0.2.0

```pattern
command [/|!]<name> [<<type>>] [\[<<type>>\]] [<<name>: <type> = %value%>]:
	aliases: <name>, <name>
	usage: <text>
	description: <text>
	trigger:
```

A command for the bot that other players write in chat. Players can't send a message that starts with `/`, so `/name` is called with `!name`. Another sign in front, such as `?name`, is kept.

Arguments go between `<` and `>`: a type, or a name and a type, such as `<amount: integer>`. With a name it also arrives as `{_amount}`. Arguments in square brackets can be left out. If what someone writes doesn't fit, the bot privately tells them the usage.

### Without arguments

```sk
command /come:
	trigger:
		go to event-player
		say "Here I am"
```

### With arguments

```sk
command /give <amount: integer> <what: item>:
	aliases: drop
	usage: !give 5 dirt
	trigger:
		go to event-player
		drop {_amount} of {_what}
		if it failed:
			say failure reason
```

### Something that can be left out

```sk
command /dance [<times: integer = 3>]:
	description: Jumps a few times
	trigger:
		loop {_times} times:
			jump
			wait 1 second
```

## Walk a way

Type: Effect
Since: 0.2.0

```pattern
(walk|move|sprint|run) %way% [%number% blocks|for %time%] [while (jumping|sprinting)]
walk %number% blocks %way%
```

Walks straight on without looking for a path. A way is `forward`, `backwards`, `left`, `right`, `north`, `south-west` and so on. For a direction like `north` the bot turns there first. Without a number it goes 1 block. It fails if something is in the way.

### Away from here

```sk
walk backwards 3 blocks
```

### By direction

```sk
walk 10 blocks north
sprint south-east for 2 seconds
```

### Over a gap

```sk
sprint forward 6 blocks while jumping
```

## Go to column or height

Type: Effect
Since: 0.2.0

```pattern
(go|walk|move) to x %number% (and|,) z %number% [digging] [for (up to|at most) %time%]
(go|walk|move) to (y|height) %number% [digging] [for (up to|at most) %time%]
```

Goes to a place when you only know part of it: anywhere above or below an x and z, or any place at a height.

### Without knowing the height

```sk
go to x 250 and z -80
```

### Down to the diamonds

```sk
hold iron pickaxe
go to y -58 digging for up to 5 minutes
```

## Start going to

Type: Effect
Since: 0.2.0

```pattern
start (going|walking|running|moving) to %place%
... stopping %number% [blocks] away
... digging
... for (up to|at most) %time%
```

Like `go to`, but the script carries on right away. Another walk or `stop moving` ends it. Use `wait until bot stops moving` to wait for it after all.

### Look around on the way

```sk
start going to {home}
while bot is moving:
	if nearest monster within 6 blocks exists:
		stop moving
		attack nearest monster
	wait 5 ticks
```

### Wait for it later

```sk
start going to 100, 64, 100
say "I'm on my way"
wait until bot stops moving
say "Here I am"
```

## Move away from

Type: Effect
Since: 0.2.0

```pattern
(move|walk|run|go|get) away from %place/entity% [until %number% blocks away] [for (up to|at most) %time%]
flee from %place/entity% [until %number% blocks away] [for (up to|at most) %time%]
```

Runs until it is 16 blocks away, or as far as you say. Gives up after 30 seconds unless you say otherwise.

### Creepers

```sk
every 5 ticks:
	if nearest creeper within 6 blocks exists:
		move away from nearest creeper
```

### Further

```sk
flee from nearest monster until 40 blocks away for up to 1 minute
```

## Stay near

Type: Effect
Since: 0.2.0

```pattern
stay within %number% blocks of %place/entity% [for %time%]
stay near %place/entity% [for %time%]
```

Goes back whenever it gets too far away. `near` is within 5 blocks. Without a time it goes on until `stop moving`.

### Guard a player

```sk
stay within 8 blocks of nearest player for 10 minutes
```

### Don't wander off

```sk
on start:
	set {home} to bot's position
	stay near {home}

every 5 ticks:
	attack nearest monster within 4 blocks
```

## Patrol

Type: Effect
Since: 0.2.0

```pattern
patrol [between] %places% [for %time%|%number% times|once]
```

Goes from place to place, then starts over. Places it can't get to are skipped. Without a time or number it goes on until `stop moving`.

### Between two places

```sk
patrol between {gate} and {tower} for 10 minutes
```

### A list

```sk
add location(0, 64, 0) to {route::*}
add location(20, 64, 0) to {route::*}
add location(20, 64, 20) to {route::*}
patrol {route::*} 3 times
```

## Circle

Type: Effect
Since: 0.2.0

```pattern
circle [around] %place/entity% [at %number% blocks] [for %time%|%number% times|once]
```

Walks in circles around something, also while it moves. 5 blocks away unless you say otherwise.

### Around home

```sk
circle around {home} at 10 blocks 2 times
```

### Around a player

```sk
circle nearest player at 3 blocks for 1 minute
```

## Sneak

Type: Effect
Since: 0.2.0

```pattern
sneak [for %time%]
(start|stop) (sneaking|crouching)
```

Holds the sneak key, or lets it go. It keeps sneaking until told to stop or until the script ends. When it sneaks, `walk forward` stops at the edge of a block instead of falling off. `go to` doesn't sneak on the way, but does again once it is there.

### Say hi

```sk
loop 3 times:
	sneak for 5 ticks
	wait 5 ticks
```

### Quietly

```sk
start sneaking
walk forward 5 blocks
stop sneaking
```

## Sprint

Type: Effect
Since: 0.2.0

```pattern
(start|stop) (sprinting|running)
```

Makes `walk forward` run from now on. `go to` always runs where it can.

### Run a bit

```sk
start sprinting
walk north 20 blocks
stop sprinting
```

### Only when it can

```sk
if bot's food is greater than 6:
	start sprinting
walk forward 10 blocks
```

## Jump more

Type: Effect
Since: 0.2.0

```pattern
jump %number% times
jump for %time%
jump %way%
(start|stop) jumping
```

Jumps several times, or once in a direction. In water, `start jumping` keeps the bot afloat.

### Be happy

```sk
jump 3 times
```

### Over a hole

```sk
jump forward
```

### Stay afloat

```sk
start jumping
wait 10 seconds
stop jumping
```

## Swim up

Type: Effect
Since: 0.2.0

```pattern
swim (up|to the surface)
```

Swims up until its head is above the water. It sinks again unless it keeps jumping.

### Get some air

```sk
if bot is in water:
	swim up
```

### Up and out

```sk
swim up
start jumping
go to {shore}
```

## Look in a direction

Type: Effect
Since: 0.2.0

```pattern
(look|face) (north|east|south|west|north-east|...)
(look|face) (up|down|left|right|straight ahead)
look at yaw %number% [and pitch %number%]
```

Turns the bot's head without needing something to look at. For yaw, 0 is south, 90 west, 180 north and 270 east. A pitch of -90 is straight up and 90 straight down.

### To the north

```sk
look north
```

### Up at the sky

```sk
look up
wait 1 second
look straight ahead
```

### Exactly

```sk
look at yaw 45 and pitch -20
```

## Turn

Type: Effect
Since: 0.2.0

```pattern
turn (left|right|up|down) [%number% [degrees]]
turn %number% [degrees] (left|right|up|down)
turn around
```

Turns the bot's head from where it is looking now. 90 degrees unless you say otherwise.

### Look around

```sk
loop 4 times:
	turn right
	wait 1 second
```

### A little

```sk
turn 15 degrees left
turn around
```

## Dismount

Type: Effect
Since: 0.2.0

```pattern
dismount
get off [the %vehicle%]
stop riding
```

Gets off the horse, boat or minecart it is on.

### Take a break

```sk
if bot is riding:
	dismount
```

### After a while

```sk
use nearest minecart
wait 10 seconds
get off the minecart
```

## Change a coordinate

Type: Effect
Since: 0.2.0

```pattern
set (x|y|z)[-coordinate] of %variable% to %number%
add %number% to (x|y|z)[-coordinate] of %variable%
remove %number% from (x|y|z)[-coordinate] of %variable%
(set|add|remove) ... (yaw|pitch) of bot ...
```

Changes one part of a place kept in a variable. With the bot's yaw or pitch it turns the bot.

### A floor higher

```sk
set {_spot} to bot's position
add 5 to y-coordinate of {_spot}
go to {_spot}
```

### At sea level

```sk
set {_spot} to {home}
set y of {_spot} to 63
```

### Turn slowly

```sk
loop 36 times:
	add 10 to bot's yaw
	wait 2 ticks
```

## Offset

Type: Expression
Since: 0.2.0

```pattern
%number% blocks (above|below|in front of|behind) %place/entity%
%number% blocks (left|right|north|east|south|west|north-east|...) of %place/entity%
(block|location) [%number% [blocks]] (above|in front of|north of|...) %place/entity%
```

A place next to another one, or the block there. `in front of`, `behind`, `left of` and `right of` go by where the bot, player, mob or block is facing. You can also say `meters`.

### What is ahead

```sk
if block in front of bot is not air:
	mine block in front of bot
```

### Stand behind someone

```sk
go to 2 blocks behind nearest player
```

### Two at once

```sk
set {_corner} to 5 blocks north of 3 blocks east of {home}
```

### With block

```sk
print block 3 below bot
```

## Relative place

Type: Type
Since: 0.2.0

```pattern
~[%number%] ~[%number%] ~[%number%]
```

A place counted from the bot, as in the game's commands. `~` is the bot's own coordinate and `~5` is five more.

### Five blocks east

```sk
go to ~5 ~ ~
```

### Straight down

```sk
mine ~ ~-1 ~
```

### Only the height is fixed

```sk
go to ~ 64 ~
```

## Vector

Type: Function
Since: 0.2.0

```pattern
vector(%number%, %number%, %number%)
%place% (+|-) %place%
%place% (*|/) %number%
```

A step in x, y and z. Add it to a place, or make it longer by multiplying. Places can be added and taken away in the same way.

### A step up

```sk
set {_top} to {home} + vector(0, 10, 0)
```

### Many steps

```sk
set {_step} to vector(1, 0, 0)
loop 5 times:
	mine {start} + {_step} * loop-value
```

### How far in each direction

```sk
print {home} - bot's position
```

## Exact coordinate

Type: Expression
Since: 0.2.0

```pattern
exact (x|y|z) of %place/entity%
(x|y|z)(-coord|-coordinate) of %place/entity%
```

`x`, `y` and `z` are the numbers of the block something is in. With `exact` you get the decimals too.

### With decimals

```sk
print "%exact x of bot%, %exact y of bot%"
```

### The block

```sk
print x-coord of bot
```

## Center and midpoint

Type: Expression
Since: 0.2.0

```pattern
(center|middle) of %block/place%
midpoint (of|between) %place% and %place%
```

The middle of the floor of a block, or the place halfway between two others.

### Meet halfway

```sk
go to midpoint between bot and nearest player
```

### Middle of a block

```sk
look at center of nearest chest
```

## Horizontal and vertical distance

Type: Expression
Since: 0.2.0

```pattern
(horizontal|vertical) distance (between|from) %place% (and|to) %place%
(horizontal|vertical) distance to %place%
```

How far away something is without counting height, or counting only height.

### On the map

```sk
print "%round(horizontal distance to {home})% blocks to go"
```

### Too deep

```sk
if vertical distance to {home} is greater than 50:
	say "That is deep"
```

## Direction to

Type: Expression
Since: 0.2.0

```pattern
direction to %place%
direction from %place% to %place%
```

Which way to go from one place to another: `north`, `north-east` and so on, or `up` and `down` if it is right above or below.

### Give directions

```sk
say "The village is %direction to {village}% of here"
```

### Compare it

```sk
if direction from {home} to bot is north or north-west:
	print "Up north"
```

## Facing

Type: Expression
Since: 0.2.0

```pattern
facing of %bot/entity/block%
%bot/entity/block%'s facing
```

Which of `north`, `east`, `south` and `west` something faces. Some blocks can also face `up` or `down`.

### Of the bot

```sk
if facing of bot is not north:
	look north
```

### Of a block

```sk
print "The chest faces %nearest chest's facing%"
```

## Yaw and pitch

Type: Expression
Since: 0.2.0

```pattern
(yaw|pitch) of %bot/entity%
%bot/entity%'s (yaw|pitch)
```

Where someone looks, in degrees. Yaw goes from 0 to 360: 0 is south, 90 west, 180 north and 270 east. Pitch goes from -90, straight up, to 90, straight down.

### Copy someone

```sk
look at yaw (yaw of nearest player) and pitch (pitch of nearest player)
```

### Is it looking down

```sk
if bot's pitch is greater than 60:
	print "I see my feet"
```

## Target block

Type: Expression
Since: 0.2.0

```pattern
[bot's] target block
block bot is looking at
```

The block the bot is looking at, up to 128 blocks away. Not set if it looks at the sky.

### Mine what it sees

```sk
look north
if target block is stone:
	mine target block
```

### Say it

```sk
print "I'm looking at %block bot is looking at%"
```

## Target entity

Type: Expression
Since: 0.2.0

```pattern
[bot's] target entity
(entity|mob|player) bot is looking at
```

The mob or player the bot is looking at, if no block is in between.

### Who is there

```sk
if target entity is set:
	say "Hello, %target entity%"
```

### Attack it

```sk
attack entity bot is looking at
```

## Blocks between two places

Type: Expression
Since: 0.2.0

```pattern
[all] [the] blocks within %place% and %place%
[all] [the] blocks (between|from) %place% (and|to) %place%
```

`within` gives every block in the box between two corners. `between` gives the blocks on a straight line. Air counts too. Up to 100000 blocks, and only where the world is loaded.

### Clear a room

```sk
loop all blocks within {corner1} and {corner2}:
	if loop-block is not air:
		mine loop-block
```

### Look for something

```sk
loop blocks within ~-5 ~-5 ~-5 and ~5 ~5 ~5:
	if loop-block is chest:
		print "A chest at %loop-block's position%"
```

### On a line

```sk
loop blocks between {a} and {b}:
	print loop-block
```

## Highest block

Type: Expression
Since: 0.2.0

```pattern
highest block at %place%
```

The highest block at an x and z that isn't air.

### Is there a roof

```sk
if y of highest block at bot is greater than bot's y:
	print "There is something above me"
```

### On top

```sk
set {_top} to highest block at 100, 0, 100
go to 1 block above {_top}
```

## Biome

Type: Expression
Since: 0.2.0

```pattern
biome (of|at) %place%
%place%'s biome
```

The biome somewhere, such as `plains` or `snowy taiga`.

### Of the bot

```sk
if bot's biome is desert or badlands:
	say "It's hot here"
```

### Somewhere else

```sk
print biome at 100, 64, 100
```

## Light level

Type: Expression
Since: 0.2.0

```pattern
light level (of|at) %place%
(sky|block) light level (of|at) %place%
```

How bright a place is, from 0 to 15. Light from the sky counts as it is at noon. Monsters appear where the block light is 0 and little light comes from the sky.

### Find dark spots

```sk
if block light level at bot is 0:
	say "We need a torch here"
```

### Under the open sky

```sk
if sky light level of bot is 15:
	print "Nothing above me"
```

## Chunk

Type: Expression
Since: 0.2.0

```pattern
chunk (of|at) %place%
```

The x and z of the chunk a place is in, as text.

### Same chunk

```sk
if chunk of bot is chunk of {home}:
	print "Close to home"
```

### Which one

```sk
print "Chunk %chunk of bot%"
```

## Block state

Type: Expression
Since: 0.2.0

```pattern
age of %block%
[block] state %text% of %block%
```

Something the game keeps about a block, by the name shown on the F3 screen. Numbers, true or false, or text.

### How far has it grown

```sk
print "%age of nearest wheat% of 7"
```

### Any state

```sk
if state "half" of nearest oak door is "lower":
	print "The lower half"
```

## Time in world

Type: Expression
Since: 0.2.0

```pattern
time in world
hour of day
time in world in ticks
days in world
```

The time in the game: as text such as `18:30`, as a number of hours, in ticks from 0 to 23999 where 0 is 6:00, or the number of days since the world began.

### Tell the time

```sk
on chat:
	if event-message is "time?":
		say "It is %time in world%"
```

### Go home in the evening

```sk
every 10 seconds:
	if hour of day is greater than 17:
		go to {home}
```

### Days

```sk
say "This is day %days in world%"
```

## Weather

Type: Expression
Since: 0.2.0

```pattern
weather [in world]
```

`clear`, `rain` or `thunder`.

### Report it

```sk
print "The weather is %weather%"
```

### Compare it

```sk
if weather is rain:
	go to {home}
```

## Difficulty

Type: Expression
Since: 0.2.0

```pattern
difficulty [of world]
```

`peaceful`, `easy`, `normal` or `hard`.

### Safe

```sk
if difficulty is peaceful:
	say "No monsters here"
```

### Report it

```sk
print difficulty
```

## Online players

Type: Expression
Since: 0.2.0

```pattern
[all] online players
number of online players
```

The names of everyone on the server, also those far away and the bot itself.

### Greet everyone

```sk
loop online players:
	if loop-player is not bot's name:
		send "Hi!" to loop-player
```

### How many

```sk
if number of online players is greater than 10:
	print "It's busy"
```

## Ping

Type: Expression
Since: 0.2.0

```pattern
ping of %player%
%bot/player%'s ping
```

How long messages between a player and the server take, in milliseconds. The server updates it now and then.

### Slow connection

```sk
if bot's ping is greater than 300:
	print "The connection is slow"
```

### Someone else's

```sk
print ping of nearest player
```

## Server address

Type: Expression
Since: 0.2.0

```pattern
server address
ip of [the] server
```

The address the bot connected to, as you typed it.

### Write it down

```sk
print "Playing on %server address%"
```

### One script for two servers

```sk
if server address contains "example":
	run command "/survival"
```

## Vehicle

Type: Expression
Since: 0.2.0

```pattern
[bot's] vehicle
```

What the bot is riding. Not set if it isn't riding anything.

### What is it

```sk
print bot's vehicle
```

### Is it a horse

```sk
if bot's vehicle is horse:
	say "Giddy up"
```

## Is day, night or raining

Type: Condition
Since: 0.2.0

```pattern
it (is|isn't|is not) (day|night)
it (is|isn't|is not) (raining|thundering|clear)
time in world is [not] (day|night)
```

True at that time of day or in that weather. It is night while players can sleep in beds, from about 18:32 to 5:28.

### Hide at night

```sk
every 10 seconds:
	if it is night:
		go to {home}
```

### Wait for the sun

```sk
wait until it is day
say "Good morning"
```

### Weather

```sk
if it is raining and it isn't thundering:
	say "Just a little rain"
```

## Block is solid, liquid or loaded

Type: Condition
Since: 0.2.0

```pattern
%block/place% is [not] (solid|passable|air|liquid|transparent)
%block/place% is [not] loaded
```

`solid` blocks can't be walked through and `passable` ones can. A place that is too far away isn't loaded, and the bot can't know what is there.

### Careful steps

```sk
if block in front of bot is passable:
	if block below 1 block in front of bot is solid:
		walk forward 1 block
```

### Lava ahead

```sk
if block in front of bot is liquid:
	turn around
```

### Close enough to know

```sk
if {mine} is not loaded:
	go to {mine}
```

## Block is grown, open or powered

Type: Condition
Since: 0.2.0

```pattern
%block% is [not] [fully] grown
%block% is [not] (open|closed)
%block% is [not] (powered|lit|waterlogged)
```

Checks the state of a crop, door, lever, lamp and so on.

### Harvest

```sk
loop all wheat within 10 blocks:
	if loop-block is fully grown:
		mine loop-block
```

### Close the door

```sk
if nearest oak door is open:
	use nearest oak door
```

### Is it on

```sk
if nearest lever is not powered:
	use nearest lever
```

## Can see

Type: Condition
Since: 0.2.0

```pattern
bot (can|can't|cannot) see %place/block/entity%
bot has line of sight to %place/block/entity%
```

True if no solid block is in between, however the bot has turned its head. It sees through glass. The same as `is visible`.

### Only what it sees

```sk
if bot can see nearest monster:
	attack nearest monster
```

### Hide

```sk
if bot can't see nearest player:
	say "Where did you go?"
```

## Can reach

Type: Condition
Since: 0.2.0

```pattern
bot (can|can't|cannot) reach %place/block/entity%
```

True if there is a way to walk there without digging. It takes up to 2 seconds to find out, and only works where the world is loaded.

### Before going

```sk
if bot can reach nearest diamond ore:
	mine nearest diamond ore
```

### Ask for help

```sk
if bot cannot reach {home}:
	say "I'm stuck"
```

## Is moving, sneaking or in water

Type: Condition
Since: 0.2.0

```pattern
%bot/entity% is [not] (moving|falling|sneaking|sprinting|swimming|gliding|riding)
%bot/entity% is [not] (on the ground|in water|in lava|burning)
bot is [not] (jumping|climbing)
bot stops moving
```

What the bot, a player or a mob is doing right now. `burning` can also be written `on fire`.

### Put out the fire

```sk
if bot is burning:
	go to nearest water
```

### Wait for the walk to end

```sk
start going to {home}
wait until bot stops moving
print "Done"
```

### Sneak along

```sk
every 5 ticks:
	if nearest player is sneaking:
		start sneaking
	else:
		stop sneaking
```

## Is online

Type: Condition
Since: 0.2.0

```pattern
%player% is [not] (online|offline)
```

True if a player is on the server, no matter how far away.

### Wait for a friend

```sk
wait until "Steve" is online
send "Hi!" to "Steve"
```

### Keep out

```sk
if "Alex" is offline:
	say "Alex isn't here"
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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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
- `event-bot`: the bot it happened to. Useful in a script that runs once for all bots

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

## Place block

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

## Ride

Type: Effect
Since: 0.2.0

```pattern
(ride|mount) %entity%
```

Gets on a horse, boat, minecart or saddled pig. Get off with `dismount`. The bot can't steer what it rides.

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
```

If something is a kind of mob that attacks players.

### When something appears

```sk
on spawn:
	if event-entity is hostile:
		print "Watch out for the %event-entity%"
```

### Nothing to fear

```sk
if nearest mob is not hostile:
	print "All good"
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

## Is sitting or saddled

Type: Condition
Since: 0.2.0

```pattern
%entity% is [not] (sitting|saddled)
```

If a tamed mob sits, or if a horse has a saddle.

### A dog

```sk
if nearest wolf is sitting:
	use nearest wolf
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

## Is turned on

Type: Condition
Since: 0.2.0

```pattern
%block% is [not] turned (on|off)
```

If a lever, button or lamp is on.

### A lever

```sk
if nearest lever is turned off:
	turn on nearest lever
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

## On console message

Type: Event
Since: 0.2.0

```pattern
on console (message|input|command):
```

Runs when you type a line in the app's console that isn't one of its own commands, such as `run` or `stop`. Write `say` in front of a line to send it to the chat instead.

Values:

- `event-message`: what you typed, as text. Also `message`
- `event-bot`: the bot you chose above the console. Not set in a script that runs once for all bots if you chose all of them

### Go where you say

```sk
on console message:
	if first word of event-message is "goto":
		set {_x} to 2nd word of event-message parsed as integer
		set {_z} to 3rd word of event-message parsed as integer
		go to x {_x} and z {_z}
```

### Split a line at commas

```sk
on console message:
	loop split event-message at ",":
		print "Part %loop-index%: %loop-value%"
```

### Tell one bot what to do

```sk
on console message:
	set {_bot} to bot named (first word of event-message)
	if {_bot} is set:
		make {_bot} say "Here I am"
	else:
		print "Start with the name of a bot"
```

## On bot connect and disconnect

Type: Event
Since: 0.2.0

```pattern
on bot (connect|join):
on bot (disconnect|leave|quit):
```

Runs when one of your bots comes online or goes offline. Only for scripts that run once for all bots. Bots that are online when the script starts don't count: use `all bots` in `on start:` for those.

Values:

- `event-bot`: the bot that came or left

### Greet the others

```sk
on bot connect:
	as event-bot:
		say "Hello, I am ready"
```

### Know who is gone

```sk
on bot disconnect:
	print "%event-bot% is gone, %size of all bots% still online"
```

## As a bot

Type: Section
Since: 0.2.0

```pattern
as %bots%:
```

Runs the lines below it as another bot: `bot` and every action in them mean that one. With several bots, each does all the lines before the next begins. Use `make all bots …` to have them do it at the same time.

### One bot by name

```sk
on start:
	as bot named "Miner":
		mine nearest iron ore
		say "I have %amount of raw iron% raw iron"
```

### Each bot in turn

```sk
on start:
	as all bots:
		print "%this bot% is at %bot's position%"
```

### Send the bot that heard it

```sk
on chat:
	if event-message is "come here":
		as event-bot:
			go to event-player
```

## Make a bot do something

Type: Effect
Since: 0.2.0

```pattern
make %bots% <effect>
```

Has a bot do one thing. Several bots do it at the same time, and the script goes on when all are done.

### All together

```sk
on start:
	make all bots go to 100, 64, 100
	make all bots say "We are here"
```

### A bot in a variable

```sk
on start:
	set {_guard} to bot named "Guard"
	make {_guard} hold best weapon
	make {_guard} attack nearest monster
```

## Bot by name

Type: Expression
Since: 0.2.0

```pattern
bot (named|called) %text%
```

One of your bots that is online, by its name in the app or its username. Not set if it isn't online. In a global variable it stays as its name, which works in the same places.

### Ask how it is

```sk
on start:
	set {_miner} to bot named "Miner"
	print "%{_miner}'s health% health at %{_miner}'s position%"
```

### Only if it is online

```sk
on start:
	if bot named "Guard" is set:
		make bot named "Guard" follow nearest player for 1 minute
	else:
		print "Guard isn't online"
```

## All bots

Type: Expression
Since: 0.2.0

```pattern
[the] (all bots|online bots)
```

Your bots that are online now. In a loop, `loop-bot` is the current one.

### List them

```sk
on start:
	loop all bots:
		print "%loop-bot%: %loop-bot's health% health"
```

### Help the weak ones

```sk
every 10 seconds:
	loop all bots:
		if health of loop-bot is less than 8:
			make loop-bot eat bread
```

## This bot and event-bot

Type: Expression
Since: 0.2.0

```pattern
this bot
event-bot
```

`this bot` is the bot that the lines run as. `event-bot` is the one the event happened to. Unlike `bot`, which is also a place, these can be kept in a variable and compared.

### Which bot heard it

```sk
on chat:
	print "%event-bot% heard %event-player% say %event-message%"
```

### Remember the last one that was hurt

```sk
on damage:
	set {hurt} to event-bot
	as all bots:
		if this bot is not event-bot:
			go to position of event-bot
```
