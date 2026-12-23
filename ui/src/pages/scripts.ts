import { api } from "../api";
import { canStart, editor as unsaved, isRunning, start } from "../actions";
import { button, enable, h, setText } from "../dom";
import { loadScripts } from "../load";
import { confirmDialog, formDialog } from "../parts/dialog";
import { scriptEditor } from "../parts/script-editor";
import { attempt, toast } from "../parts/toast";
import { botsRunning, count, scriptSettings, state, watch } from "../state";
import { scriptOptions } from "./script-options";

const NEW_SCRIPT = `on start:
\tprint "Hello, I am %bot's name%"
`;

/** Where a script is running, in words, or nothing. */
function runningOn(name: string): string {
  const places = botsRunning(name).map((b) => b.config.name);
  if (state.globalScripts.includes(name)) places.unshift("all bots, once");
  if (places.length > 4) return `Running on ${count(places.length, "bot")}`;
  return places.length ? `Running on ${places.join(", ")}` : "";
}

export function scriptsPage() {
  let open: string | null = null;
  let editor: ReturnType<typeof scriptEditor> | null = null;
  let timer: number | undefined;
  let dirty = false;
  let mistakeAt: number | null = null;

  const list = h("ul", { class: "script-list" });
  const title = h("h1");
  const running = h("p", { class: "soft", role: "status" });
  const run = button("Run", () => attempt(() => start(open!)), { class: "primary" });
  const stop = button("Stop", () => attempt(() => api.haltScript(open!)));
  const options = scriptOptions();
  const pane = h("div", { class: "editor" });
  const saved = h("p", { class: "soft", role: "status" });
  const jump = button("Go to the line", () => mistakeAt && editor?.goTo(mistakeAt), { hidden: true });
  const page = h(
    "div",
    { class: "script-page" },
    h(
      "header",
      {},
      h("div", {}, title, running),
      h("div", { class: "row" }, button("Delete", () => remove()), stop, run),
    ),
    options.el,
    pane,
    h("div", { class: "save-state" }, saved, jump),
  );
  const nothing = h("div", { class: "empty" });

  const say = (text: string, mistake = false) => {
    saved.textContent = text;
    saved.className = mistake ? "problem" : "soft";
    const line = mistake ? /^.*?\bLine (\d+)\b/i.exec(text)?.[1] : undefined;
    mistakeAt = line ? Number(line) : null;
    jump.hidden = !mistakeAt;
    editor?.markMistake(mistakeAt);
  };

  /** Saves what was typed since the last time. Tells whether nothing is left unsaved. */
  const flush = async (): Promise<boolean> => {
    if (!dirty || !open || !editor) return true;
    clearTimeout(timer);
    dirty = false;
    const [name, from] = [open, editor];
    try {
      const mistake = await api.saveScript(name, from.source());
      if (editor !== from || dirty) return !dirty;
      if (mistake) say(`Saved, but it won't run yet. ${mistake}`, true);
      else say(isRunning(name) ? "Saved. Stop it and run it again to use the changes." : "Saved");
      return true;
    } catch (e) {
      dirty = true;
      say(`Not saved: ${e}`, true);
      return false;
    }
  };
  unsaved.flush = flush;

  const edited = () => {
    dirty = true;
    if (saved.textContent !== "Saving…") say("Saving…");
    clearTimeout(timer);
    timer = window.setTimeout(flush, 600);
  };

  let asked = 0;
  async function show(name: string | null) {
    const mine = ++asked;
    if (!(await flush())) return toast("Save this script before you open another one.", "error");
    let source = "";
    let problem = "";
    if (name !== null) {
      try {
        source = await api.readScript(name);
      } catch (e) {
        problem = String(e);
      }
    }
    if (mine !== asked) return;
    editor?.close();
    editor = null;
    dirty = false;
    open = problem ? null : name;
    page.hidden = open === null;
    nothing.hidden = open !== null;
    if (open === null) {
      nothing.replaceChildren(
        h("h2", {}, problem ? `"${name}" couldn't be opened` : "Write your first script"),
        h(
          "p",
          {},
          problem ||
            "Scripts tell bots what to do in plain English, like Skript. Start typing and you see what they can do.",
        ),
        problem ? button("Try again", () => show(name)) : button("New script", create, { class: "primary" }),
      );
    } else {
      editor = scriptEditor(source, edited);
      pane.replaceChildren(editor.el);
      say("");
    }
    update();
  }

  async function remove() {
    const name = open!;
    const sure = await confirmDialog(
      `Delete "${name}"?`,
      "The script file is removed for good. Bots already running it carry on until you stop them.",
      "Delete script",
    );
    if (!sure) return;
    clearTimeout(timer);
    dirty = false;
    await attempt(async () => {
      const at = state.scripts.indexOf(name);
      await api.deleteScript(name);
      await loadScripts();
      await show(state.scripts[Math.min(at, state.scripts.length - 1)] ?? null);
    });
  }

  function create() {
    const name = h("input", { required: true, maxlength: 64, autofocus: true });
    formDialog({
      title: "New script",
      fields: [h("label", {}, "Name", name)],
      submit: h("button", { class: "primary" }, "Create script"),
      work: async () => {
        const chosen = name.value.trim();
        await api.createScript(chosen, NEW_SCRIPT);
        await loadScripts();
        await show(chosen);
      },
    });
  }

  let shown = "";
  function update() {
    const items = state.scripts.map((name) => ({ name, on: isRunning(name), where: runningOn(name) }));
    const key = JSON.stringify([open, items]);
    if (key !== shown) {
      shown = key;
      const focused = list.contains(document.activeElement);
      list.replaceChildren(
        ...items.map(({ name, on, where }) =>
          h(
            "li",
            {},
            h(
              "button",
              { type: "button", "aria-current": name === open && "true", title: where || undefined, onClick: () => show(name) },
              h("span", {}, name),
              on && h("span", { class: "dot", role: "img", "aria-label": "running" }),
            ),
          ),
        ),
      );
      if (focused) list.querySelector<HTMLElement>("[aria-current]")?.focus();
    }
    if (!open) return;
    setText(title, open);
    const global = scriptSettings(open).mode === "global";
    const can = canStart(open);
    const where = runningOn(open);
    setText(running, where || (can || global ? "Not running" : "Not running. Connect a bot to run it."));
    enable(run, can);
    enable(stop, !!where);
    options.update(open);
  }

  watch(["scripts", "bots"], update);
  page.hidden = true;
  nothing.append(h("p", { class: "loading" }, "Loading your scripts"));

  return {
    el: h(
      "section",
      { class: "fill scripts", "aria-label": "Scripts" },
      h("aside", {}, button("New script", create), list),
      h("div", { class: "script-main" }, page, nothing),
    ),
    async load() {
      try {
        await loadScripts();
        await show(state.scripts[0] ?? null);
      } catch (e) {
        nothing.replaceChildren(
          h("h2", {}, "Your scripts couldn't be loaded"),
          h("p", {}, String(e)),
          button("Try again", () => this.load()),
        );
      }
    },
    left: () => void flush(),
  };
}
