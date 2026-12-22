import "@fontsource/pixelify-sans/latin-500.css";
import "@fontsource-variable/atkinson-hyperlegible-next/index.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "./style.css";

import { accountsView, signInFinished } from "./accounts-view";
import { api } from "./api";
import { botDialog } from "./bot-dialog";
import { botView, type BotView } from "./bot-view";
import { attempt, h, openDialog, toast } from "./dom";
import { scriptsView, type ScriptsView } from "./scripts-view";
import { isActive, state, STATUS_TEXT } from "./state";

type Page = { name: "bot"; id: string | null } | { name: "scripts" } | { name: "accounts" };

let page: Page = { name: "bot", id: null };
let currentBot: BotView | null = null;
let currentScripts: ScriptsView | null = null;

const main = h("main");
const botList = h("ul", { class: "bot-list" });
const groupBar = h("div", { class: "group", role: "group", "aria-label": "Ticked bots" });
const navScripts = h("button", { class: "plain", onClick: () => go({ name: "scripts" }) }, "Scripts");
const navAccounts = h("button", { class: "plain", onClick: () => go({ name: "accounts" }) }, "Accounts");

document.querySelector("#app")!.append(
  h(
    "nav",
    { class: "sidebar", "aria-label": "Main" },
    h(
      "div",
      { class: "sidebar-top" },
      h("h2", {}, "Bots"),
      h("button", { onClick: () => addBot() }, "Add bot"),
    ),
    botList,
    groupBar,
    h("div", { class: "sidebar-end" }, navScripts, navAccounts),
  ),
  main,
);

function addBot() {
  botDialog(null, async (config) => {
    await loadBots();
    await go({ name: "bot", id: config.id });
  });
}

async function loadBots() {
  const bots = await attempt(api.listBots);
  if (bots) state.bots = new Map(bots.map((b) => [b.config.id, b]));
}

/** Each navigation gets a number so a slow one can't replace a newer one. */
let navigation = 0;

async function go(next: Page) {
  const mine = ++navigation;
  await currentScripts?.flush();
  if (next.name === "bot") {
    const id = next.id && state.bots.has(next.id) ? next.id : (state.bots.keys().next().value ?? null);
    const log = id ? ((await attempt(() => api.botLog(id))) ?? []) : [];
    if (mine !== navigation) return;
    state.log = log;
    next = { name: "bot", id };
  }
  if (mine !== navigation) return;
  page = next;
  currentBot = null;
  currentScripts = null;
  if (page.name === "scripts") {
    currentScripts = scriptsView(() => {});
    main.replaceChildren(currentScripts.el);
  } else if (page.name === "accounts") {
    main.replaceChildren(accountsView(() => go({ name: "accounts" })));
  } else {
    const bot = page.id ? state.bots.get(page.id) : undefined;
    if (bot) {
      currentBot = botView(bot, () => {
        if (state.bots.has(bot.config.id)) {
          currentBot?.update();
          renderSidebar();
        } else {
          void go({ name: "bot", id: null });
        }
      });
      main.replaceChildren(currentBot.el);
    } else {
      main.replaceChildren(
        h(
          "section",
          { class: "empty" },
          h("h1", {}, "Add your first bot"),
          h(
            "p",
            {},
            "Give it a name and a server to join. Use servers you own or that allow bots, since many others ban them.",
          ),
          h("button", { class: "primary", onClick: () => addBot() }, "Add bot"),
        ),
      );
    }
  }
  renderSidebar();
}

const rows = new Map<string, { li: HTMLElement; update(): void }>();

function botRow(id: string) {
  const tick = h("input", {
    type: "checkbox",
    onChange: () => {
      if (tick.checked) state.ticked.add(id);
      else state.ticked.delete(id);
      renderGroup();
    },
  });
  const name = h("span", { class: "name" });
  const status = h("span", { class: "status" });
  const open = h("button", { class: "plain", onClick: () => go({ name: "bot", id }) }, name, status);
  const li = h("li", {}, tick, open);
  return {
    li,
    update() {
      const bot = state.bots.get(id)!;
      const { snapshot, config } = bot;
      name.textContent = config.name;
      status.textContent = snapshot.script ?? STATUS_TEXT[snapshot.status];
      li.dataset.status = snapshot.status;
      tick.checked = state.ticked.has(id);
      tick.setAttribute("aria-label", `Tick ${config.name}`);
      if (page.name === "bot" && page.id === id) open.setAttribute("aria-current", "true");
      else open.removeAttribute("aria-current");
    },
  };
}

function renderSidebar() {
  for (const id of rows.keys()) if (!state.bots.has(id)) rows.delete(id);
  for (const id of state.bots.keys()) if (!rows.has(id)) rows.set(id, botRow(id));
  const wanted = [...state.bots.keys()].map((id) => rows.get(id)!);
  for (const row of wanted) row.update();
  // Moving elements would drop keyboard focus, so only do it when needed.
  if (wanted.length !== botList.children.length || wanted.some((r, i) => botList.children[i] !== r.li)) {
    botList.replaceChildren(...wanted.map((r) => r.li));
  }
  navScripts.setAttribute("aria-current", String(page.name === "scripts"));
  navAccounts.setAttribute("aria-current", String(page.name === "accounts"));
  renderGroup();
}

/** Does something to every ticked bot and reports the ones it didn't work for. */
async function forTicked(work: (id: string) => Promise<void>) {
  const failures: string[] = [];
  for (const id of state.ticked) {
    try {
      await work(id);
    } catch (e) {
      failures.push(`${state.bots.get(id)?.config.name}: ${e}`);
    }
  }
  if (failures.length) toast(failures.join("\n"));
}

function renderGroup() {
  const ticked = [...state.ticked].flatMap((id) => state.bots.get(id) ?? []);
  groupBar.hidden = ticked.length === 0;
  if (!ticked.length) return groupBar.replaceChildren();
  const button = (label: string, enabled: boolean, onClick: () => void) =>
    h("button", { disabled: !enabled, onClick }, label);
  const focused = [...groupBar.querySelectorAll("button")].indexOf(
    document.activeElement as HTMLButtonElement,
  );
  groupBar.replaceChildren(
    h("p", {}, ticked.length === 1 ? "1 bot ticked" : `${ticked.length} bots ticked`),
    button("Connect", ticked.some((b) => !isActive(b)), () => forTicked(api.connect)),
    button("Disconnect", ticked.some(isActive), () => forTicked(api.disconnect)),
    button("Run script", ticked.some((b) => b.snapshot.status === "online"), chooseGroupScript),
    button("Stop scripts", ticked.some((b) => b.snapshot.script), () => forTicked(api.stopScript)),
  );
  if (focused >= 0) groupBar.querySelectorAll("button")[focused]?.focus();
}

function chooseGroupScript() {
  const script = h("select", {}, ...state.scripts.map((s) => h("option", { value: s }, s)));
  const dialog = openDialog(
    "Run a script on the ticked bots",
    h(
      "form",
      {
        onSubmit: async (e: Event) => {
          e.preventDefault();
          dialog.close();
          await currentScripts?.flush();
          await forTicked((id) => api.runScript(id, script.value));
        },
      },
      h("label", {}, "Script", script),
      h(
        "div",
        { class: "actions" },
        h("button", { type: "button", onClick: () => dialog.close() }, "Cancel"),
        h("button", { class: "primary", disabled: state.scripts.length === 0 }, "Run script"),
      ),
    ),
  );
}

await api.onBot((event) => {
  if (event.type === "log") {
    if (page.name === "bot" && page.id === event.bot) currentBot?.addLine(event.line);
    return;
  }
  const bot = state.bots.get(event.snapshot.id);
  if (!bot) return;
  bot.snapshot = event.snapshot;
  if (page.name === "bot" && page.id === bot.config.id) currentBot?.update();
  renderSidebar();
});
await api.onSignIn(async (result) => {
  await signInFinished(result);
  if (page.name === "accounts") await go(page);
});
state.scripts = (await attempt(api.listScripts)) ?? [];
state.accounts = (await attempt(api.listAccounts)) ?? [];
await loadBots();
await go({ name: "bot", id: null });
