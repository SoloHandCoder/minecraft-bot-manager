import { connect, disconnect } from "../actions";
import { button, h, setText } from "../dom";
import { meter } from "../parts/meter";
import { type Bot, count, isActive, isOnline, playsAs, state, STATUS_TEXT } from "../state";

/** One row for each bot. Rows are updated in place, so that focus stays where it is. */
export function botTable(chosen: Set<string>, open: (id: string) => void, choose: () => void) {
  const rows = new Map<string, ReturnType<typeof row>>();
  const all = h("input", {
    type: "checkbox",
    "aria-label": "Choose all bots",
    onChange: () => {
      chosen.clear();
      if (all.checked) for (const id of state.bots.keys()) chosen.add(id);
      choose();
    },
  });
  const body = h("tbody");
  const el = h(
    "table",
    { class: "bot-table" },
    h(
      "thead",
      {},
      h(
        "tr",
        {},
        h("th", { class: "pick" }, all),
        ...["Bot", "Status", "Health", "Scripts"].map((t) => h("th", { scope: "col" }, t)),
        h("th", {}, h("span", { class: "hidden" }, "Connect or disconnect")),
      ),
    ),
    body,
  );

  function row(id: string) {
    const bot = () => state.bots.get(id) as Bot;
    const pick = h("input", {
      type: "checkbox",
      onChange: () => {
        if (pick.checked) chosen.add(id);
        else chosen.delete(id);
        choose();
      },
    });
    const name = button("", () => open(id), { class: "name" });
    const where = h("span", { class: "sub" });
    const status = h("span", { class: "status" });
    const detail = h("span", { class: "sub" });
    const health = meter("health");
    const scripts = h("span", { class: "scripts-cell" });
    const toggle = button("", () => (isActive(bot()) ? disconnect : connect)([bot()]));
    const tr = h(
      "tr",
      {
        onClick: (e: MouseEvent) => {
          if (!(e.target as Element).closest("button, .pick") && getSelection()?.isCollapsed) open(id);
        },
      },
      h("td", { class: "pick" }, h("label", {}, pick)),
      h("td", {}, name, where),
      h("td", {}, status, detail),
      h("td", {}, health.el),
      h("td", {}, scripts),
      h("td", { class: "end" }, toggle),
    );
    return {
      tr,
      name,
      update() {
        const { config, snapshot: s } = bot();
        setText(name, config.name);
        setText(where, `${playsAs(config)} on ${config.server}`);
        setText(status, STATUS_TEXT[s.status]);
        status.dataset.status = s.status;
        setText(detail, s.detail ?? "");
        detail.title = s.detail ?? "";
        health.set(s.health);
        health.el.hidden = !isOnline(bot());
        setText(
          scripts,
          s.scripts.length > 2 ? count(s.scripts.length, "script") : s.scripts.join(", "),
        );
        scripts.title = s.scripts.join(", ");
        setText(toggle, isActive(bot()) ? "Disconnect" : "Connect");
        toggle.setAttribute("aria-label", `${toggle.textContent} ${config.name}`);
        pick.checked = chosen.has(id);
        pick.setAttribute("aria-label", `Choose ${config.name}`);
        tr.classList.toggle("chosen", pick.checked);
      },
    };
  }

  return {
    el,
    focus: (id: string) => rows.get(id)?.name.focus(),
    update() {
      for (const id of rows.keys()) if (!state.bots.has(id)) rows.delete(id);
      for (const id of state.bots.keys()) if (!rows.has(id)) rows.set(id, row(id));
      const wanted = [...state.bots.keys()].map((id) => rows.get(id)!);
      for (const r of wanted) r.update();
      // Moving elements would drop keyboard focus, so only do it when needed.
      if (wanted.length !== body.children.length || wanted.some((r, i) => body.children[i] !== r.tr)) {
        body.replaceChildren(...wanted.map((r) => r.tr));
      }
      all.checked = chosen.size > 0 && chosen.size === state.bots.size;
      all.indeterminate = chosen.size > 0 && !all.checked;
    },
  };
}
