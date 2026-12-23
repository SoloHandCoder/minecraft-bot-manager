import { api, type ConsoleLine } from "../api";
import { button, h, setOptions } from "../dom";
import { controls } from "../parts/controls";
import { joined, logView, MAX_LINES } from "../parts/log-view";
import { succeeds } from "../parts/toast";
import { type Bot, isActive, state, STATUS_TEXT, watch } from "../state";
import { consoleInput } from "./console-input";

const KINDS: [ConsoleLine["kind"], string][] = [
  ["chat", "Chat"],
  ["script", "Scripts"],
  ["info", "Activity"],
  ["error", "Errors"],
  ["input", "Input"],
];
const EMPTY = "Everything your bots and scripts do shows up here.";

/** One log for all bots, with a line to write in. */
export function consolePage() {
  const target = h("select", { "aria-label": "Bot", class: "target" });
  const chosen = (): Bot[] | null => {
    const bot = state.bots.get(target.value);
    return bot ? [bot] : null;
  };
  const bar = controls(chosen);
  const log = logView({ label: "Console", empty: EMPTY, named: true });

  const kinds = new Set(KINDS.map(([kind]) => kind));
  let typing: number | undefined;
  let problem = "";
  const search = h("input", {
    type: "search",
    placeholder: "Find in the console",
    "aria-label": "Find in the console",
    onInput: () => {
      clearTimeout(typing);
      typing = window.setTimeout(refill, 120);
    },
  });

  const wanted = (line: ConsoleLine) => {
    // Lines about no bot in particular matter to every one of them.
    if (target.value && line.bot && line.bot !== target.value) return false;
    if (!kinds.has(line.kind)) return false;
    const text = search.value.trim().toLowerCase();
    return !text || line.text.toLowerCase().includes(text);
  };
  const refill = () =>
    log.set(
      state.console.filter(wanted),
      state.console.length ? "Nothing here matches what you chose to see." : problem || EMPTY,
    );
  const clear = () => {
    state.console = [];
    refill();
  };

  const filters = KINDS.map(([kind, label]) => {
    const el = button(label, () => {
      if (!kinds.delete(kind)) kinds.add(kind);
      el.setAttribute("aria-pressed", String(kinds.has(kind)));
      refill();
    }, { class: "filter", "aria-pressed": "true" });
    return el;
  });

  const input = consoleInput(async (text) => {
    if (text.toLowerCase() === "clear") {
      clear();
      return true;
    }
    log.follow();
    return succeeds(() => api.consoleInput(chosen() ? target.value : null, text));
  });

  const update = () => {
    const before = target.value;
    setOptions(target, [
      ["", "All bots"],
      ...[...state.bots.values()].map((b): [string, string] => [
        b.config.id,
        isActive(b) ? b.config.name : `${b.config.name} (${STATUS_TEXT.offline.toLowerCase()})`,
      ]),
    ]);
    if (target.value !== before) refill();
    bar.update();
  };
  target.addEventListener("change", () => {
    bar.update();
    refill();
  });
  watch(["bots"], update);
  update();

  let early: ConsoleLine[] | null = [];
  return {
    el: h(
      "section",
      { class: "fill console", "aria-label": "Console" },
      h("div", { class: "bar" }, target, bar.el),
      h(
        "div",
        { class: "filters" },
        h("div", { class: "group", role: "group", "aria-label": "What to show" }, ...filters),
        search,
        button("Clear", clear, { class: "quiet" }),
      ),
      log.el,
      input.el,
    ),
    shown: input.focus,
    async load() {
      try {
        state.console = await api.consoleLog();
      } catch (e) {
        problem = `Earlier lines couldn't be loaded: ${e} New ones still show up here.`;
      } finally {
        state.console = joined(state.console, early ?? []);
        early = null;
        refill();
      }
    },
    add(line: ConsoleLine) {
      if (early) return void early.push(line);
      state.console.push(line);
      // Trimmed now and then, since it costs time on long lists.
      if (state.console.length > MAX_LINES + 500) state.console = state.console.slice(-MAX_LINES);
      if (wanted(line)) log.add(line);
    },
  };
}
