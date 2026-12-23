import { type CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { HighlightStyle, indentService, indentUnit, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { EditorState, type Extension } from "@codemirror/state";
import { tags } from "@lezer/highlight";

const KEYWORDS =
  /^(?:on|at|every|function|return|options|if|else|while|loop|times|exit|continue|stop|wait|until|is|are|isn't|aren't|not|and|or|contains?|has|doesn't|set|to|add|remove|delete|clear|from)\b/i;
const ACTIONS =
  /^(?:say|send|run command|print|go|walk|follow|jump|look|mine|break|use|attack|collect|pick up|hold|eat|drink|drop|open|close|take|put|buy|sell|place|fill|plant|harvest|sleep|wake|wear|equip|unequip|select|swap|move|toggle|activate|deactivate|turn|switch|press|push|pull|ring|craft|smelt|cook|rename|feed|breed|shear|milk|tame|ride|mount|dismount|kill|shoot|block with|left[- ]click|punch)\b/i;

const skript = StreamLanguage.define({
  token(stream) {
    if (stream.eatSpace()) return null;
    if (stream.match(/^#.*/)) return "comment";
    if (stream.match(/^"(?:%[^%]*%|""|[^"%])*"?/)) return "string";
    if (stream.match(/^\{[^}]*\}/)) return "variableName";
    if (stream.match(/^\d+(?:\.\d+)?/)) return "number";
    if (stream.match(ACTIONS)) return "propertyName";
    if (stream.match(KEYWORDS)) return "keyword";
    if (!stream.match(/^[\w'-]+/)) stream.next();
    return null;
  },
  languageData: { commentTokens: { line: "#" } },
});

const colours = HighlightStyle.define([
  { tag: tags.comment, color: "#5d6659", fontStyle: "italic" },
  { tag: tags.string, color: "#2a5f27" },
  { tag: tags.variableName, color: "#8a4b00" },
  { tag: tags.number, color: "#9c231c" },
  { tag: tags.propertyName, color: "#274b9f", fontWeight: "700" },
  { tag: tags.keyword, color: "#6b2a85" },
]);

/** Lines below one that ends in : belong to it. */
const indent = indentService.of((context, pos) => {
  const line = context.state.doc.lineAt(pos);
  const atStart = pos === line.from;
  if (atStart && line.number === 1) return 0;
  const above = atStart ? context.state.doc.line(line.number - 1) : line;
  const text = atStart ? above.text : above.text.slice(0, pos - line.from);
  const width = context.lineIndent(above.from);
  return /:\s*(#.*)?$/.test(text) ? width + context.unit : width;
});

export const language: Extension = [
  skript,
  syntaxHighlighting(colours),
  indent,
  indentUnit.of("\t"),
  EditorState.tabSize.of(4),
];

const LINES: [string, string][] = [
  ["on start:", "When the script starts"],
  ["on chat:", "When someone sends a message"],
  ["on damage:", "When the bot gets hurt"],
  ["on death:", "When the bot dies"],
  ["on player join:", "When someone joins"],
  ["on player quit:", "When someone leaves"],
  ["every 5 seconds:", "Again and again"],
  ["if bot has bread:", "Only when something is true"],
  ["else:", "Otherwise"],
  ["loop 5 times:", "Repeat"],
  ["loop all oak logs within 20 blocks:", "Once for each thing"],
  ["while bot has room:", "As long as something is true"],
  ['say "hello"', "Chat"],
  ['send "hello" to nearest player', "Private message"],
  ['run command "/home"', "Run a server command"],
  ['print "hello"', "Write to the bot's activity"],
  ["wait 2 seconds", "Pause"],
  ["wait until bot's health is 20 for up to 1 minute", "Pause until something is true"],
  ["set {_name} to ", "Remember something"],
  ["add 1 to {_count}", "Count, or add to a list"],
  ["go to 100, 64, 200", "Walk to a place"],
  ["go to nearest player", "Walk to something"],
  ["follow nearest player", "Keep following"],
  ["stop moving", "Stand still"],
  ["look at nearest player", "Turn to face something"],
  ["mine nearest oak log", "Walk to a block and break it"],
  ["use nearest lever", "Right-click a block or mob"],
  ["attack nearest monster within 5 blocks", "Walk to a mob and hit it once"],
  ["collect items within 16 blocks", "Pick up what lies around"],
  ["hold diamond pickaxe", "Take something in hand"],
  ["eat bread", "Eat or drink"],
  ["drop all cobblestone", "Throw items away"],
  ["open nearest chest", "Open a chest or barrel"],
  ["take 10 iron ingots from chest", "From the open chest"],
  ["put all cobblestone in chest", "Into the open chest"],
  ["close chest", "Close the open chest"],
  ["buy 5 bookshelves from nearest librarian for at most 10 emeralds", "Trade with a villager"],
  ["sell all wheat to nearest farmer", "Trade with a villager"],
  ["if it failed:", "When the last action didn't work"],
  ["exit loop", "Leave a loop early"],
  ["stop script", "End the whole script"],
  ["on respawn:", "When the bot is back after dying"],
  ["on pickup:", "When the bot picks something up"],
  ["on private message:", "When someone whispers to the bot"],
  ["on server message:", "When the server writes in the chat"],
  ["on break of diamond ore:", "When someone breaks a block nearby"],
  ["on place:", "When someone places a block nearby"],
  ["on spawn of monster:", "When a mob appears"],
  ["on death of zombie:", "When a mob dies nearby"],
  ["on player coming within 10 blocks:", "When someone comes close"],
  ["on player leaving 10 blocks:", "When someone goes away"],
  ["on health change:", "When the bot's health changes"],
  ["on hunger change:", "When the bot's food changes"],
  ["on inventory change:", "When a slot changes"],
  ["on tool break:", "When a tool is used up"],
  ["on chest open:", "When a chest nearby is opened"],
  ["on weather change:", "When it starts or stops raining"],
  ["on arrive:", "When the bot gets where it goes"],
  ["on world change:", "When the bot changes worlds"],
  ["at 18:00:", "At a time of day"],
  ["place torch on block below bot", "Place a block"],
  ["fill 0, 64, 0 to 5, 65, 0 with cobblestone", "Place many blocks"],
  ["use bone meal on nearest wheat", "Use an item on a block or mob"],
  ["plant wheat seeds on nearest farmland", "Plant something"],
  ["harvest all wheat within 20 blocks and replant", "Only what is fully grown"],
  ["open nearest oak door", "Doors, trapdoors and gates"],
  ["close nearest oak door", "Only if it is open"],
  ["turn on nearest lever", "Only if it is off"],
  ["sleep", "In the nearest bed"],
  ["wake up", "Get out of bed"],
  ["wear best armour", "Put on the strongest armour"],
  ["wear diamond chestplate", "Put something on"],
  ["take off everything", "Take off all armour"],
  ["hold best weapon", "Take the strongest weapon in hand"],
  ["hold best tool for stone", "Take the fastest tool in hand"],
  ["hold shield in off hand", "Use the other hand"],
  ["swap hands", "Swap both hands"],
  ["select slot 0", "Hold a hotbar slot, 0 to 8"],
  ["move slot 20 to slot 1", "Rearrange the inventory"],
  ["craft 4 sticks", "Make items"],
  ["smelt all raw iron", "Use a furnace nearby"],
  ['rename diamond sword to "Sting"', "Use an anvil nearby"],
  ["feed all cows within 10 blocks", "Breed or heal animals"],
  ["shear nearest sheep", "Get wool"],
  ["milk nearest cow", "Fill a bucket"],
  ["tame nearest wolf", "Make it yours"],
  ["ride nearest horse", "Get on"],
  ["dismount", "Get off"],
  ["kill nearest zombie", "Fight until it is dead"],
  ["shoot nearest skeleton", "Use a bow"],
  ["block with shield for 2 seconds", "Hold up a shield"],
];

const VALUES: [string, string][] = [
  ["nearest ", "The nearest block, mob or player"],
  ["all ", "All of a kind, nearest first"],
  ["bot's health", "0 to 20"],
  ["bot's food", "0 to 20"],
  ["bot's level", "Experience level"],
  ["bot's position", "Where the bot is"],
  ["bot's inventory", "Everything it carries"],
  ["bot's held item", "What is in its hand"],
  ["bot's name", "Its username"],
  ["amount of ", "How many the bot carries"],
  ["block below bot", "The block it stands on"],
  ["distance to ", "In blocks"],
  ["random integer between 1 and 10", "A random number"],
  ["bot's world", "Such as overworld"],
  ["event-message", "What was said, inside on chat"],
  ["event-player", "Who said it, joined or left"],
  ["event-damage", "Health lost, inside on damage"],
  ["event-world", "The world the bot is in"],
  ["loop-value", "The current thing in a loop"],
  ["trades of nearest villager", "What a villager offers"],
  ["item in slot 0", "What is in a slot"],
  ["amount of empty slots", "How much room there is"],
  ["best weapon", "The strongest one it carries"],
  ["best tool for ", "The fastest one it carries"],
  ["durability of bot's held item", "How much use is left"],
  ["enchantments of ", "Of an item"],
  ["custom name of ", "Of an item or mob"],
  ["armour points of bot", "0 to 20"],
  ["bot's potion effects", "The effects it has"],
  ["lines of nearest sign", "What a sign says"],
  ["any ", "A group, such as any log or any food"],
  ["event-block", "The block of the event"],
  ["event-item", "The item of the event"],
  ["event-entity", "The mob or player of the event"],
  ["event-location", "Where it happened"],
  ["attacker", "Who hurt the bot, inside on damage"],
];

export function complete(context: CompletionContext): CompletionResult | null {
  const line = context.state.doc.lineAt(context.pos);
  const before = line.text.slice(0, context.pos - line.from);
  const typed = before.trimStart();
  if (typed.includes("#") || (typed === "" && !context.explicit)) return null;
  const options = (list: [string, string][]) =>
    list.map(([label, detail]) => ({ label: label.trimEnd(), apply: label, detail, type: "keyword" }));
  const lines = LINES.filter(([label]) => label.startsWith(typed.toLowerCase()));
  if (lines.length) return { from: context.pos - typed.length, options: options(lines), filter: false };
  // Inside a text, only suggest between percent signs.
  const quotes = typed.split('"').length - 1;
  if (quotes % 2 === 1 && typed.slice(typed.lastIndexOf('"')).split("%").length % 2 === 1) return null;
  const word = /[\w'-]+$/.exec(typed)?.[0] ?? "";
  if (!word && !context.explicit) return null;
  return { from: context.pos - word.length, options: options(VALUES) };
}
