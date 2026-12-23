import { loadBots } from "../load";
import { button, h, setText } from "../dom";
import { controls } from "../parts/controls";
import { attempt } from "../parts/toast";
import { type Bot, count, state, watch } from "../state";
import { accounts } from "./accounts";
import { botDialog } from "./bot-dialog";
import { botTable } from "./bot-table";
import { botView } from "./bot-view";

/** The list of all bots, or one of them. */
export function botsPage() {
  let open: AbortController | null = null;
  let loading = true;
  let failed: string | null = null;

  const chosen = new Set<string>();
  const chosenBots = (): Bot[] | null =>
    chosen.size ? [...chosen].flatMap((id) => state.bots.get(id) ?? []) : null;

  const bar = controls(chosenBots);
  const table = botTable(chosen, show, () => update());
  const about = h("p", { class: "about", role: "status" });
  const add = () => botDialog(null, (config) => show(config.id));
  const addButton = button("Add bot", add, { class: "primary" });

  const empty = h(
    "div",
    { class: "empty" },
    h("h2", {}, "Add your first bot"),
    h(
      "p",
      {},
      "Give it a name and a server to join. Use servers you own or that allow bots, since many others ban them.",
    ),
    button("Add bot", add, { class: "primary" }),
  );
  const wait = h("p", { class: "loading" }, "Loading your bots");
  const reason = h("p", {});
  const problem = h(
    "div",
    { class: "empty" },
    h("h2", {}, "Your bots couldn't be loaded"),
    reason,
    button("Try again", () => load()),
  );
  const filled = h("div", { class: "bots" }, h("div", { class: "bar" }, about, bar.el), table.el);
  const list = h(
    "div",
    { class: "page list-page" },
    h("header", {}, h("h1", {}, "Bots"), addButton),
    wait,
    problem,
    empty,
    filled,
    accounts(),
  );
  const el = h("section", { class: "fill", "aria-label": "Bots" }, list);

  function update() {
    for (const id of chosen) if (!state.bots.has(id)) chosen.delete(id);
    const none = !state.bots.size;
    wait.hidden = !loading || !none;
    problem.hidden = !failed || !none;
    setText(reason, failed ?? "");
    empty.hidden = loading || !!failed || !none;
    filled.hidden = none;
    addButton.hidden = none;
    setText(about, chosen.size ? `${count(chosen.size, "bot")} chosen` : "All bots");
    bar.update();
    table.update();
  }

  async function load() {
    [loading, failed] = [true, null];
    update();
    failed = await loadBots();
    loading = false;
    update();
  }

  function show(id: string | null) {
    const from = open ? el.querySelector<HTMLElement>(".bot")?.dataset.id : undefined;
    open?.abort();
    open = null;
    const bot = id && state.bots.get(id);
    if (!bot) {
      el.replaceChildren(list);
      update();
      if (from) table.focus(from);
      return;
    }
    open = new AbortController();
    const view = botView(bot, show, open.signal);
    el.replaceChildren(view.el);
    void attempt(view.load);
  }

  watch(["bots", "accounts"], update);
  update();
  return { el, load, showList: () => open && show(null) };
}
