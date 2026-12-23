import { api, type LogLine, type QuickAction } from "../api";
import { connect, disconnect, runOn, stopOn } from "../actions";
import { button, enable, form, h, setOptions, setText } from "../dom";
import { loadBots } from "../load";
import { confirmDialog } from "../parts/dialog";
import { joined, logView } from "../parts/log-view";
import { meter } from "../parts/meter";
import { attempt } from "../parts/toast";
import { type Bot, isActive, isOnline, plain, playsAs, state, STATUS_TEXT, watch } from "../state";
import { botDialog } from "./bot-dialog";
import { inventory } from "./inventory";

/** Gets the lines of the bot being looked at. */
export let onLine: ((bot: string, line: LogLine) => void) | null = null;

/** Everything about one bot. Built once, then updated in place so typing isn't interrupted. */
export function botView(first: Bot, show: (id: string | null) => void, signal: AbortSignal) {
  const id = first.config.id;
  const bot = () => state.bots.get(id) ?? first;
  const quick = (action: QuickAction) => attempt(() => api.quickAction(id, action));

  const others = h("select", { "aria-label": "Go to another bot", onChange: () => show(others.value) });
  const title = h("h1");
  const where = h("p", { class: "soft" });
  const status = h("span", { class: "status", role: "status" });
  const detail = h("p", { class: "detail" });
  const toggle = button("", () => (isActive(bot()) ? disconnect : connect)([bot()]));

  const health = meter("health");
  const food = meter("food");
  const level = h("dd");
  const position = h("dd", { class: "number" });
  const world = h("dd");
  const fact = (name: string, value: HTMLElement) => h("div", {}, h("dt", {}, name), value);
  const facts = h(
    "dl",
    { class: "facts" },
    fact("Health", h("dd", {}, health.el)),
    fact("Food", h("dd", {}, food.el)),
    fact("Level", level),
    fact("Position", position),
    fact("World", world),
  );

  const log = logView({
    label: "Chat and activity",
    empty: "Chat and activity show up here once the bot connects.",
    named: false,
  });
  const message = h("input", {
    maxlength: 256,
    placeholder: "Say something, or type a /command",
    "aria-label": "Chat message",
    autocomplete: "off",
  });
  const send = h("button", {}, "Send");
  const chat = form({ class: "row" }, send, async () => {
    const text = message.value;
    if (!text.trim()) return;
    message.value = "";
    await attempt(async () => {
      try {
        await api.chat(id, text);
      } catch (error) {
        message.value ||= text;
        throw error;
      }
    });
  }, message, send);

  const script = h("select", { "aria-label": "Script", onChange: () => update() });
  const run = h("button", { class: "primary" }, "Run");
  const runForm = form({ class: "row" }, run, () => runOn([bot()], script.value), script, run);
  const running = h("ul", { class: "running" });

  const axes = ["X", "Y", "Z"].map((axis) =>
    h("input", { type: "number", step: 1, required: true, "aria-label": axis, placeholder: axis }),
  );
  const go = h("button", {}, "Go");
  const goForm = form({ class: "row" }, go, () => {
    const [x, y, z] = axes.map((a) => a.valueAsNumber);
    return quick({ kind: "go_to", x, y, z });
  }, ...axes, go);

  const player = h("input", {
    required: true,
    maxlength: 16,
    pattern: "[A-Za-z0-9_]{1,16}",
    title: "Letters, numbers and _, up to 16 characters",
    placeholder: "Player name",
    "aria-label": "Player to follow",
    autocomplete: "off",
  });
  const follow = h("button", {}, "Follow");
  const followForm = form(
    { class: "row" },
    follow,
    () => quick({ kind: "follow", player: player.value }),
    player,
    follow,
  );

  const items = inventory();
  const players = h("ul", { class: "players" });
  const nobody = h("p", { class: "soft" });

  const remove = async () => {
    const sure = await confirmDialog(
      `Delete ${bot().config.name}?`,
      "It leaves its server and is removed from this app. Your scripts are kept.",
      "Delete bot",
    );
    if (!sure) return;
    await attempt(async () => {
      await api.deleteBot(id);
      state.bots.delete(id);
      const error = await loadBots();
      show(null);
      if (error) throw error;
    });
  };

  const el = h(
    "div",
    { class: "page bot", "data-id": id },
    h("nav", { class: "crumbs", "aria-label": "Bots" }, button("All bots", () => show(null), { class: "back" }), others),
    h(
      "header",
      {},
      h("div", {}, h("div", { class: "title" }, title, status), where),
      h(
        "div",
        { class: "row" },
        button("Edit", () => botDialog(bot().config, () => update())),
        button("Delete", remove),
        toggle,
      ),
    ),
    detail,
    facts,
    h(
      "div",
      { class: "columns" },
      h("section", { class: "activity" }, h("h2", {}, "Chat and activity"), log.el, chat),
      h(
        "div",
        { class: "side" },
        h("section", {}, h("h2", {}, "Scripts"), runForm, running),
        h("section", {}, h("h2", {}, "Move"), goForm, followForm),
        h("section", {}, h("h2", {}, "Players online"), players, nobody),
      ),
      items.el,
    ),
  );

  let shownScripts = "";
  let shownPlayers = "";
  function update() {
    const { config, snapshot: s } = bot();
    const online = isOnline(bot());
    setText(title, config.name);
    setText(where, `${playsAs(config)} on ${config.server}`);
    setText(status, STATUS_TEXT[s.status]);
    status.dataset.status = s.status;
    setText(detail, s.detail ?? "");
    detail.hidden = !s.detail;
    detail.classList.toggle("problem", s.status === "offline");
    setText(toggle, isActive(bot()) ? "Disconnect" : "Connect");
    toggle.className = isActive(bot()) ? "" : "primary";
    others.hidden = state.bots.size < 2;
    setOptions(others, [
      ["", "Another bot"],
      ...[...state.bots.values()]
        .filter((b) => b.config.id !== id)
        .map((b): [string, string] => [b.config.id, b.config.name]),
    ]);

    facts.hidden = !online;
    health.set(s.health);
    food.set(s.food);
    setText(level, String(s.level));
    setText(position, s.position ? s.position.map(Math.floor).join(", ") : "Unknown");
    setText(world, plain(s.dimension ?? "unknown"));

    setOptions(script, state.scripts.length ? state.scripts.map((n) => [n, n]) : [["", "No scripts yet"]]);
    script.disabled = !state.scripts.length;
    enable(run, online && !!script.value && !s.scripts.includes(script.value));
    for (const b of [go, follow, send]) enable(b, online);
    message.disabled = !online;
    message.placeholder = online ? "Say something, or type a /command" : "Connect the bot to chat";

    const scripts = JSON.stringify(s.scripts);
    if (scripts !== shownScripts) {
      shownScripts = scripts;
      running.hidden = !s.scripts.length;
      running.replaceChildren(
        ...s.scripts.map((name) =>
          h("li", {}, h("span", {}, name), button("Stop", () => stopOn([bot()], name), { "aria-label": `Stop ${name}` })),
        ),
      );
    }
    const names = JSON.stringify(s.players);
    if (names !== shownPlayers) {
      shownPlayers = names;
      players.hidden = !s.players.length;
      players.replaceChildren(
        ...s.players.map((name) =>
          h("li", {}, button(name, () => {
            player.value = name;
            player.focus();
          }, { class: "quiet", title: `Put ${name} in the follow field` })),
        ),
      );
    }
    nobody.hidden = s.players.length > 0;
    setText(nobody, online ? "Nobody yet." : "Connect the bot to see who is on its server.");
    items.el.hidden = !online;
    items.update(s);
  }

  // Lines that arrive while the earlier ones load are added after them.
  let early: LogLine[] | null = [];
  const line = (l: LogLine) => ({ ...l, bot: id });
  onLine = (from, l) => {
    if (from !== id) return;
    if (early) early.push(l);
    else log.add(line(l));
  };
  signal.addEventListener("abort", () => (onLine = null));
  watch(["bots", "scripts", "accounts"], update, signal);
  update();

  return {
    el,
    async load() {
      let before: LogLine[] = [];
      try {
        before = await api.botLog(id);
      } finally {
        const late = early ?? [];
        early = null;
        if (!signal.aborted) log.set(joined(before, late).map(line));
      }
    },
  };
}
