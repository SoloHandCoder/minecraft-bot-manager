import { type CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { HighlightStyle, indentService, indentUnit, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { EditorState, type Extension } from "@codemirror/state";
import { tags } from "@lezer/highlight";

const KEYWORDS =
  /^(?:on|every|function|return|options|if|else|while|loop|times|exit|continue|stop|wait|until|where|input|is|are|isn't|aren't|not|and|or|contains?|has|doesn't|set|to|add|remove|delete|clear|from)\b/i;
const ACTIONS =
  /^(?:say|send|run command|print|go|walk|follow|jump|look|mine|break|use|attack|collect|pick up|hold|eat|drink|drop|open|close|take|put|buy|sell)\b/i;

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
  ["loop players in radius 10 of bot:", "Once for each player around"],
  ["loop blocks in radius 5 of bot where [block input is not air]:", "Once for each block around"],
  ["if any player is in radius 10 of bot:", "Only when somebody is close"],
  ["if there are at least 3 monsters in radius 10 of bot:", "Only when there are that many"],
  ["mine vein of nearest coal ore", "Break ore that belongs together"],
  ["mine whole tree at nearest log", "Break all logs of a tree"],
  ["go to nearest free spot to nearest chest", "Walk to where the bot fits"],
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
  ["players in radius 10 of bot", "Everyone around a place"],
  ["entities in radius 10 of bot", "Mobs and players around a place"],
  ["blocks in radius 5 of bot", "Blocks around a place, air too"],
  ["exposed ores in radius 20 of bot", "Ore that touches air"],
  ["visible players", "Players the bot has a clear view of"],
  ["2nd nearest ", "The one after the nearest"],
  ["furthest ", "The one furthest away"],
  ["weakest monster in radius 10 of bot", "The one with the least health"],
  ["ripe crops in radius 10 of bot", "Crops that are fully grown"],
  ["vein of nearest ", "Ore that belongs together"],
  ["nearest free spot", "The nearest place the bot fits"],
  ["locations of all players in radius 50 of bot", "Where each of them is"],
  ["where [input is ", "Keep only some of a list"],
  ["sorted by distance", "Or by health, name, height or amount"],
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
