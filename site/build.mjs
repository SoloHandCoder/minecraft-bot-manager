// Builds the website from docs/ and the starter scripts: npm run site
import { cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { Marked } from "marked";

const root = new URL("../", import.meta.url);
const out = new URL("site/dist/", root);
const read = (path) => readFileSync(new URL(path, root), "utf8");
const REPO = "https://github.com/SoloHandCoder/minecraft-bot-manager";

const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

const TOKEN =
  /(?<comment>#.*)|(?<string>"(?:%[^%]*%|""|[^"%])*")|(?<variable>\{[^}]*\})|(?<action>\b(?:say|send|run command|print|go|follow|jump|look|mine|use|attack|collect|hold|eat|drop|open|close|take|put|buy|sell)\b)|(?<keyword>\b(?:on|every|function|return|options|if|else|while|loop|times|exit|continue|stop|wait|until|is|are|not|and|or|contains|has|set|to|add|remove|delete|from)\b)|(?<number>\b\d+\b)|[\w'-]+|[^\w]/gi;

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
  ["index.html", "Home"],
  ["download.html", "Download"],
  ["getting-started.html", "Getting started"],
  ["scripting.html", "Scripting"],
  ["examples.html", "Examples"],
];

function page(file, title, description, body) {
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
</head>
<body>
<header class="top"><nav aria-label="Main">${nav}<a href="${REPO}">GitHub</a></nav></header>
<main>${body}</main>
<footer>Not made by or connected with Mojang or Microsoft. Only use bots on servers you own or that allow them.</footer>
</body>
</html>
`,
  );
}

function doc(file, source, title, description) {
  const { html, headings } = render(read(source));
  const contents = headings.map(([id, name]) => `<li><a href="#${id}">${name}</a></li>`).join("");
  page(
    file,
    `${title} - Minecraft Bot Manager`,
    description,
    `<div class="doc"><nav class="contents" aria-label="On this page"><ul>${contents}</ul></nav><article>${html}</article></div>`,
  );
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
for (const [from, to] of [
  ["site/style.css", "style.css"],
  ["site/app.png", "app.png"],
  ["src-tauri/icons/128x128.png", "icon.png"],
  ["node_modules/@fontsource/pixelify-sans/files/pixelify-sans-latin-500-normal.woff2", "pixelify.woff2"],
  ["node_modules/@fontsource/jetbrains-mono/files/jetbrains-mono-latin-400-normal.woff2", "mono.woff2"],
  [
    "node_modules/@fontsource-variable/atkinson-hyperlegible-next/files/atkinson-hyperlegible-next-latin-wght-normal.woff2",
    "atkinson.woff2",
  ],
]) {
  cpSync(new URL(from, root), new URL(to, out));
}

page(
  "index.html",
  "Minecraft Bot Manager",
  "Run several Minecraft bots from one desktop app, and tell them what to do in plain English.",
  read("site/home.html").replace(/<sk>([\s\S]*?)<\/sk>/g, (_, code) => script(code.trim())),
);
page(
  "download.html",
  "Download - Minecraft Bot Manager",
  "Download Minecraft Bot Manager for Windows, macOS or Linux.",
  read("site/download.html").replaceAll("REPO", REPO),
);
doc("getting-started.html", "docs/getting-started.md", "Getting started", "Add a bot, connect it and run a script.");
doc("scripting.html", "docs/scripting.md", "Scripting", "Everything a bot script can do.");

const examples = readdirSync(new URL("core/starter-scripts/", root))
  .sort()
  .map((file) => {
    const name = file.replace(".sk", "").replaceAll("-", " ");
    return `<h2 id="${slug(name)}">${name[0].toUpperCase()}${name.slice(1)}</h2>\n${script(read(`core/starter-scripts/${file}`))}`;
  });
page(
  "examples.html",
  "Examples - Minecraft Bot Manager",
  "Bot scripts that come with the app.",
  `<div class="doc"><article><h1>Examples</h1><p>These come with the app. Change the options at the top to suit you, or copy parts into a script of your own.</p>${examples.join("\n")}</article></div>`,
);
console.log("Built site/dist");
