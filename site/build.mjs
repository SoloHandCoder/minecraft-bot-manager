// Builds the website from docs/ and the starter scripts: npm run site
import { cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { Marked } from "marked";

const root = new URL("../", import.meta.url);
const out = new URL("site/dist/", root);
const read = (path) => readFileSync(new URL(path, root), "utf8");
const REPO = "https://github.com/SoloHandCoder/minecraft-bot-manager";

const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

const TOKEN =
  /(?<comment>#.*)|(?<string>"(?:%[^%]*%|""|[^"%])*")|(?<variable>\{[^}]*\})|(?<action>\b(?:say|send|run command|print|make|go|follow|jump|look|mine|use|attack|collect|hold|eat|drop|open|close|take|put|buy|sell)\b)|(?<keyword>\b(?:on|every|as|local|function|return|options|if|else|while|loop|times|exit|continue|stop|wait|until|is|are|not|and|or|contains|has|set|to|add|remove|delete|from)\b)|(?<number>\b\d+\b)|[\w'-]+|[^\w]/gi;

const highlight = (code) =>
  code.replace(TOKEN, (text, ...args) => {
    const kind = Object.entries(args.at(-1)).find(([, v]) => v !== undefined)?.[0];
    return kind ? `<span class="${kind}">${escape(text)}</span>` : escape(text);
  });
const script = (code) => `<pre tabindex="0"><code>${highlight(code.trimEnd())}</code></pre>`;

const slug = (text) => text.toLowerCase().replace(/<[^>]+>/g, "").replace(/[^\w]+/g, "-").replace(/^-|-$/g, "");

function render(markdown) {
  const headings = [];
  const marked = new Marked({
    renderer: {
      heading({ tokens, depth }) {
        const html = this.parser.parseInline(tokens);
        const id = slug(html);
        if (depth === 2) headings.push([id, html]);
        return `<h${depth} id="${id}">${html}</h${depth}>\n`;
      },
      code: ({ text, lang }) => (lang === "sk" ? script(text) : `<pre tabindex="0"><code>${escape(text)}</code></pre>`),
      link({ href, tokens }) {
        return `<a href="${escape(href.replace(/\.md(?=#|$)/, ".html"))}">${this.parser.parseInline(tokens)}</a>`;
      },
    },
  });
  const html = marked
    .parse(markdown)
    .replaceAll("<table>", '<div class="table" tabindex="0"><table>')
    .replaceAll("</table>", "</table></div>");
  return { html, headings };
}

const PAGES = [
  ["documentation.html", "Documentation"],
  ["scripting.html", "Scripting guide"],
  ["examples.html", "Examples"],
  ["getting-started.html", "Getting started"],
  ["download.html", "Download"],
];

function page(file, title, description, body, head = "") {
  const nav = PAGES.map(
    ([href, name]) => `<a href="${href}"${href === file ? ' aria-current="page"' : ""}>${name}</a>`,
  ).join("");
  writeFileSync(
    new URL(file, out),
    `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title}</title>
<meta name="description" content="${description}">
<link rel="icon" href="icon.png">
<link rel="stylesheet" href="style.css">
<script src="theme.js"></script>${head}
</head>
<body>
<header class="top"><div><a class="brand" href="index.html"><img src="icon.png" width="28" height="28" alt="">Minecraft Bot Manager</a><nav aria-label="Main">${nav}<a href="${REPO}">GitHub</a></nav><button type="button" id="theme" hidden>Dark mode</button></div></header>
<main>${body}</main>
<footer><p>Not made by or connected with Mojang or Microsoft. Only use bots on servers you own or that allow them.</p></footer>
</body>
</html>
`,
  );
}

/** A page to read: its title, what is on it, and the text. */
function article(file, title, description, html, headings) {
  const contents = headings.map(([id, name]) => `<li><a href="#${id}">${name}</a></li>`).join("");
  page(
    file,
    `${title} - Minecraft Bot Manager`,
    description,
    `<div class="doc"><h1>${title}</h1><nav class="contents" aria-label="On this page"><ul>${contents}</ul></nav><article>${html}</article></div>`,
  );
}

function doc(file, source, title, description) {
  const { html, headings } = render(read(source));
  article(file, title, description, html.replace(/<h1.*<\/h1>\n/, ""), headings);
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
for (const [from, to] of [
  ["site/style.css", "style.css"],
  ["site/app.png", "app.png"],
  ["site/theme.js", "theme.js"],
  ["site/documentation.css", "documentation.css"],
  ["site/documentation.js", "documentation.js"],
  ["src-tauri/icons/128x128.png", "icon.png"],
  ["node_modules/@fontsource/jetbrains-mono/files/jetbrains-mono-latin-400-normal.woff2", "mono.woff2"],
  [
    "node_modules/@fontsource-variable/atkinson-hyperlegible-next/files/atkinson-hyperlegible-next-latin-wght-normal.woff2",
    "atkinson.woff2",
  ],
]) {
  cpSync(new URL(from, root), new URL(to, out));
}

const download = read("site/download.html").replaceAll("REPO", REPO);
article(
  "download.html",
  "Download",
  "Download Minecraft Bot Manager for Windows, macOS or Linux.",
  download,
  [...download.matchAll(/<h2 id="(.+?)">(.+?)<\/h2>/g)].map(([, id, name]) => [id, name]),
);
doc("getting-started.html", "docs/getting-started.md", "Getting started", "Add a bot, connect it and run a script.");
doc("scripting.html", "docs/scripting.md", "Scripting guide", "Everything a bot script can do.");

const examples = readdirSync(new URL("core/starter-scripts/", root))
  .sort()
  .map((file) => {
    const name = file.replace(".sk", "").replaceAll("-", " ");
    const title = name[0].toUpperCase() + name.slice(1);
    return { heading: [slug(name), title], code: script(read(`core/starter-scripts/${file}`)) };
  });
article(
  "examples.html",
  "Examples",
  "Bot scripts that come with the app.",
  `<p>These come with the app. Change the options at the top to suit you, or copy parts into a script of your own.</p>${examples
    .map(({ heading: [id, title], code }) => `<h2 id="${id}">${title}</h2>\n${code}`)
    .join("\n")}`,
  examples.map(({ heading }) => heading),
);
const TYPES = {
  Event: "Something that happens, and starts your lines.",
  Condition: "Something that is true or not.",
  Effect: "Something the bot does.",
  Expression: "A value to use in a line.",
  Type: "A kind of value, and how to write one.",
  Function: "Works something out from other values.",
  Section: "Decides if, or how often, lines run.",
  Structure: "A part of a script that stands on its own.",
};
const plural = (type) => `${type}s`;

/** Each file in docs/syntax/ is an addon: a title, a line about it, and its entries. */
function readAddon(file) {
  const [intro, ...entries] = read(`docs/syntax/${file}`).split(/^## /m);
  const [, name] = intro.match(/^# (.+)/);
  return {
    name,
    about: intro.replace(/^# .+/, "").trim(),
    entries: entries.map((entry) => {
      const title = entry.slice(0, entry.indexOf("\n")).trim();
      const fail = (what) => {
        throw new Error(`${file}: "${title}" ${what}`);
      };
      const [about, ...examples] = entry.slice(title.length).split(/^### /m);
      const type = about.match(/^Type: (.+)$/m)?.[1].trim();
      if (!TYPES[type]) fail(`has an unknown type: ${type}`);
      const since = about.match(/^Since: (.+)$/m)?.[1].trim() ?? fail("doesn't say since when");
      const pattern = about.match(/```pattern\n([\s\S]*?)\n```/)?.[1] ?? fail("has no pattern");
      const [description, values] = about
        .slice(about.indexOf("\n```", about.indexOf("```pattern")) + 4)
        .split(/^Values:$/m);
      if (type === "Event" && !values) fail("doesn't list its values");
      if (examples.length < 2) fail("needs at least two examples");
      return {
        title,
        type,
        since,
        pattern,
        description: description.trim(),
        values: values
          ? [...values.matchAll(/^- `([^`]+)`: (.+(?:\n {2,}.+)*)/gm)].map(([, value, meaning]) => [value, meaning])
          : [],
        examples: examples.map((example) => ({
          name: example.slice(0, example.indexOf("\n")).trim(),
          code: example.match(/```sk\n([\s\S]*?)```/)?.[1] ?? fail("has an example without a script"),
        })),
      };
    }),
  };
}

/** Marks the values and the signs in a pattern. `\\%` in it is a real percent sign. */
const showPattern = (pattern) =>
  escape(pattern.replaceAll("\\%", "\0"))
    .replace(/%[^%\s][^%\n]*%/g, (value) => `<span class="value">${value}</span>`)
    .replace(/[[\]()|]/g, (sign) => `<span class="sign">${sign}</span>`)
    .replaceAll("\0", "%");

const ids = new Set();
function entryCard(entry, addon) {
  let id = slug(entry.title);
  if (ids.has(id)) id = `${id}-${slug(entry.type)}`;
  if (ids.has(id)) throw new Error(`Two entries are called "${entry.title}"`);
  ids.add(id);
  const inline = (text) => new Marked().parseInline(text);
  const tabs = entry.examples
    .map(
      ({ name }, i) =>
        `<button type="button" role="tab" id="${id}-tab-${i}" aria-controls="${id}-example-${i}" aria-selected="${i === 0}"${i ? ' tabindex="-1"' : ""}>${escape(name)}</button>`,
    )
    .join("");
  const panels = entry.examples
    .map(
      ({ name, code }, i) =>
        `<div role="tabpanel" id="${id}-example-${i}" aria-labelledby="${id}-tab-${i}"><h4>${escape(name)}</h4><button type="button" class="copy">Copy</button>${script(code)}</div>`,
    )
    .join("");
  const values = entry.values.length
    ? `<h3>${entry.type === "Event" ? "Event values" : "Values"}</h3><dl>${entry.values.map(([value, meaning]) => `<div><dt><code>${escape(value)}</code></dt><dd>${inline(meaning)}</dd></div>`).join("")}</dl>`
    : "";
  return `<article class="entry" id="${id}" data-type="${entry.type}" data-addon="${escape(addon)}">
<header><h2><a href="#${id}">${escape(entry.title)}</a> <small>${entry.type}</small></h2><p class="from">${escape(addon)} <small>${entry.since}+</small></p></header>
<pre class="pattern" tabindex="0"><code>${showPattern(entry.pattern)}</code></pre>
<div class="about">${new Marked().parse(entry.description)}</div>
${values}
<details><summary>Examples <small>${entry.examples.length}</small></summary><div role="tablist" aria-label="Examples of ${escape(entry.title)}">${tabs}</div>${panels}</details>
</article>`;
}

// What comes with the app goes first.
const addons = readdirSync(new URL("docs/syntax/", root))
  .filter((file) => file.endsWith(".md"))
  .sort((a, b) => (b === "built-in.md") - (a === "built-in.md") || a.localeCompare(b))
  .map(readAddon);
const order = Object.keys(TYPES);
const all = addons
  .flatMap((addon) => addon.entries.map((entry) => ({ entry, addon: addon.name })))
  .sort(
    (a, b) =>
      order.indexOf(a.entry.type) - order.indexOf(b.entry.type) || a.entry.title.localeCompare(b.entry.title),
  );
const SAMPLES = {
  Event: "on player join:",
  Condition: "bot's health is less than 10",
  Effect: "mine nearest diamond ore",
  Expression: "distance to nearest player",
  Type: "10, 64, -20",
  Function: "round(2.7)",
  Section: "loop all players:",
  Structure: "function greet(name):",
};
const countOf = (type) => all.filter(({ entry }) => entry.type === type).length;
const counts = `<ul class="counts">${order
  .map(
    (type) =>
      `<li><a href="documentation.html?type=${type}" data-type="${type}"><b>${countOf(type)}</b><strong>${plural(type)}</strong><span>${TYPES[type]}</span><code>${escape(SAMPLES[type])}</code></a></li>`,
  )
  .join("")}</ul>`;
page(
  "index.html",
  "Minecraft Bot Manager",
  "Run several Minecraft bots from one desktop app, and tell them what to do in plain English.",
  read("site/home.html")
    .replace("TOTAL", all.length)
    .replace("COUNTS", counts)
    .replace(/<sk>([\s\S]*?)<\/sk>/g, (_, code) => script(code.trim())),
);
const filter = (group, value, label, about, count) =>
  `<li><button type="button" data-${group}="${escape(value)}" aria-pressed="false" title="${escape(about)}"><span>${escape(label)}</span> <small>${count}</small></button></li>`;
page(
  "documentation.html",
  "Documentation - Minecraft Bot Manager",
  "Every event, condition, effect and expression for bot scripts, with examples. Search it or filter by type.",
  `<div class="syntax">
<aside aria-label="Filters">
<h2>Syntax types</h2>
<ul class="types">${order.map((type) => filter("type", type, plural(type), TYPES[type], countOf(type))).join("")}</ul>
<h2>Addons</h2>
<ul>${addons.map((addon) => filter("addon", addon.name, addon.name, addon.about, addon.entries.length)).join("")}</ul>
</aside>
<div class="results">
<h1 class="hidden">Documentation</h1>
<search>
<div class="bar"><input type="search" id="search" placeholder="Search, for example: nearest block" aria-label="Search the documentation" autocomplete="off" spellcheck="false"></div>
<p class="filters"><span id="count" role="status">${all.length} entries</span> <span id="chips"></span></p>
</search>
<p id="nothing" hidden>Nothing matches that. Try fewer or shorter words, or remove a filter.</p>
<div id="entries">${all.map(({ entry, addon }) => entryCard(entry, addon)).join("\n")}</div>
</div>
</div>`,
  '\n<link rel="stylesheet" href="documentation.css">\n<script src="documentation.js" defer></script>',
);
console.log(`Built site/dist, with ${all.length} documentation entries`);
