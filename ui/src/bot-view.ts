import { api, type LogLine, type QuickAction } from "./api";
import { botDialog } from "./bot-dialog";
import { attempt, confirmDialog, h } from "./dom";
import { type Bot, isActive, plain, state, STATUS_TEXT } from "./state";

const MAX_LINES = 500;
const time = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });

export interface BotView {
  el: HTMLElement;
  update(): void;
  addLine(line: LogLine): void;
  updateScripts(): void;
}

/** Everything about one bot. Built once, then updated in place so typing isn't interrupted. */
export function botView(bot: Bot, changed: () => void): BotView {
  const id = bot.config.id;
  const act = (work: () => Promise<unknown>) => () => attempt(work);
  const quick = (action: QuickAction) => attempt(() => api.quickAction(id, action));

  const title = h("h1");
  const where = h("p", { class: "where" });
  const detail = h("p", { class: "detail", role: "status" });
  const connect = h("button", {
    onClick: act(() =>
      isActive(bot) ? api.disconnect(id) : api.connect(id),
    ),
  });
  const vitals = h("dl", { class: "vitals" });

  const log = h("div", { class: "log", tabindex: 0, role: "log", "aria-label": "Activity" });
  const emptyLog = h("p", { class: "hint" }, "Chat and activity will show up here once the bot connects.");
  const message = h("input", {
    maxlength: 256,
    placeholder: "Say something, or type a /command",
    "aria-label": "Chat message",
  });
  const send = h("button", {}, "Send");
  const chatForm = h(
    "form",
    {
      class: "row",
      onSubmit: async (e: Event) => {
        e.preventDefault();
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
      },
    },
    message,
    send,
  );

  const script = h("select", { "aria-label": "Script" });
  const run = h("button", {
    class: "primary",
    onClick: act(() =>
      bot.snapshot.script ? api.stopScript(id) : api.runScript(id, script.value),
    ),
  });
  const running = h("p", { class: "hint", role: "status" });

  const axes = ["X", "Y", "Z"].map((axis) =>
    h("input", { type: "number", step: 1, required: true, "aria-label": axis, placeholder: axis }),
  );
  const go = h("button", {}, "Go");
  const goForm = h(
    "form",
    {
      class: "row",
      onSubmit: (e: Event) => {
        e.preventDefault();
        const [x, y, z] = axes.map((a) => Math.floor(a.valueAsNumber));
        quick({ kind: "go_to", x, y, z });
      },
    },
    ...axes,
    go,
  );
  const player = h("input", {
    required: true,
    maxlength: 16,
    pattern: "[A-Za-z0-9_]{1,16}",
    title: "Letters, numbers and _, up to 16 characters",
    placeholder: "Player name",
    "aria-label": "Player to follow",
    list: "players",
  });
  const players = h("datalist", { id: "players" });
  const follow = h("button", {}, "Follow");
  const followForm = h(
    "form",
    {
      class: "row",
      onSubmit: (e: Event) => {
        e.preventDefault();
        quick({ kind: "follow", player: player.value });
      },
    },
    player,
    players,
    follow,
  );

  const slots = h("div", { class: "slots", role: "list", "aria-label": "Inventory" });
  const online = h("p", { class: "players" });

  const el = h(
    "section",
    { class: "bot" },
    h(
      "header",
      {},
      h("div", {}, title, where),
      h(
        "div",
        { class: "row" },
        h(
          "button",
          {
            onClick: () =>
              botDialog(bot.config, (config) => {
                bot.config = config;
                changed();
              }),
          },
          "Edit",
        ),
        h(
          "button",
          {
            onClick: async () => {
              const sure = await confirmDialog(
                `Delete ${bot.config.name}?`,
                "It leaves its server and is removed from this app. Your scripts are kept.",
                "Delete bot",
              );
              if (!sure) return;
              await attempt(async () => {
                await api.deleteBot(id);
                state.bots.delete(id);
                state.ticked.delete(id);
                changed();
              });
            },
          },
          "Delete",
        ),
        connect,
      ),
    ),
    detail,
    vitals,
    h(
      "div",
      { class: "columns" },
      h("div", { class: "panel activity" }, h("h2", {}, "Chat and activity"), log, chatForm),
      h(
        "div",
        { class: "side" },
        h(
          "div",
          { class: "panel" },
          h("h2", {}, "Script"),
          h("div", { class: "row" }, script, run),
          running,
        ),
        h("div", { class: "panel" }, h("h2", {}, "Move"), goForm, followForm),
        h("div", { class: "panel" }, h("h2", {}, "Inventory"), slots),
        h("div", { class: "panel" }, h("h2", {}, "Players online"), online),
      ),
    ),
  );

  const lineEl = (line: LogLine) =>
    h(
      "p",
      { class: `line ${line.kind}` },
      h("time", {}, time.format(line.at)),
      h("span", {}, line.text),
    );

  const addLine = (line: LogLine) => {
    emptyLog.remove();
    // Only follow new lines if the reader hasn't scrolled up.
    const atEnd = log.scrollHeight - log.scrollTop - log.clientHeight < 40;
    log.append(lineEl(line));
    while (log.childElementCount > MAX_LINES) log.firstElementChild?.remove();
    if (atEnd) log.scrollTop = log.scrollHeight;
  };

  const updateScripts = () => {
    const chosen = script.value;
    script.replaceChildren(...state.scripts.map((s) => h("option", { value: s }, s)));
    if (state.scripts.includes(chosen)) script.value = chosen;
  };

  let shownInventory = "";
  const updateInventory = () => {
    const { inventory, held_slot } = bot.snapshot;
    const key = JSON.stringify([inventory, held_slot, bot.snapshot.status]);
    if (key === shownInventory) return;
    shownInventory = key;
    const bySlot = new Map(inventory.map((i) => [i.slot, i]));
    // Laid out as in the game: three rows of storage, then the hotbar.
    const order = [...Array(27).keys()].map((i) => i + 9).concat([...Array(9).keys()]);
    slots.replaceChildren(
      ...order.map((slot) => {
        const item = bySlot.get(slot);
        const held = slot === held_slot && bot.snapshot.status === "online";
        return h(
          "div",
          {
            class: `slot${slot < 9 ? " hotbar" : ""}${held ? " held" : ""}`,
            role: "listitem",
            title: item ? `${item.count} ${plain(item.name)}` : undefined,
            "aria-label": item
              ? `${item.count} ${plain(item.name)}${held ? ", in hand" : ""}`
              : "Empty",
          },
          item && h("span", {}, plain(item.name)),
          item && item.count > 1 && h("b", {}, String(item.count)),
        );
      }),
    );
  };

  const update = () => {
    const { config, snapshot: s } = bot;
    const ready = s.status === "online";
    title.textContent = config.name;
    const as =
      config.login.kind === "offline"
        ? config.login.username
        : (state.accounts.find((a) => a.uuid === (config.login as { account: string }).account)
            ?.username ?? "a signed-out account");
    where.textContent = `${as} on ${config.server}`;
    detail.textContent = s.detail ?? "";
    detail.hidden = !s.detail;
    connect.textContent = isActive(bot) ? "Disconnect" : "Connect";
    connect.className = isActive(bot) ? "" : "primary";

    const facts: [string, string][] = ready
      ? [
          ["Health", `${Math.ceil(s.health)} of 20`],
          ["Food", `${s.food} of 20`],
          ["Level", String(s.level)],
          ["Position", s.position ? s.position.map((n) => Math.floor(n)).join(", ") : "Unknown"],
          ["World", plain(s.dimension ?? "unknown")],
        ]
      : [["Status", STATUS_TEXT[s.status]]];
    vitals.replaceChildren(
      ...facts.map(([k, v]) => h("div", {}, h("dt", {}, k), h("dd", {}, v))),
    );

    run.textContent = s.script ? "Stop" : "Run";
    run.className = s.script ? "danger" : "primary";
    run.disabled = !s.script && (!ready || state.scripts.length === 0);
    script.disabled = !!s.script;
    running.textContent = s.script
      ? `Running: ${s.script}`
      : ready
        ? ""
        : "Connect the bot to run scripts and move it.";
    running.hidden = !running.textContent;
    for (const button of [go, follow]) button.disabled = !ready || !!s.script;
    send.disabled = message.disabled = !ready;

    players.replaceChildren(...s.players.map((p) => h("option", { value: p })));
    online.textContent = s.players.length ? s.players.join(", ") : "Nobody to show yet.";
    updateInventory();
  };

  log.append(...(state.log.length ? state.log.map(lineEl) : [emptyLog]));
  requestAnimationFrame(() => (log.scrollTop = log.scrollHeight));
  updateScripts();
  update();
  return { el, update, addLine, updateScripts };
}
