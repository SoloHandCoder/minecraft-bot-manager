import { autocompletion } from "@codemirror/autocomplete";
import { indentWithTab } from "@codemirror/commands";
import { EditorState } from "@codemirror/state";
import { keymap } from "@codemirror/view";
import { basicSetup, EditorView } from "codemirror";
import { api } from "./api";
import { attempt, confirmDialog, h, openDialog, toast } from "./dom";
import { complete, language } from "./language";
import { state } from "./state";

const NEW_SCRIPT = `on start:
\tprint "Hello, I am %bot's name%"
`;

export interface ScriptsView {
  el: HTMLElement;
  /** Saves anything typed in the last moment. */
  flush(): Promise<void>;
}

export function scriptsView(changed: () => void): ScriptsView {
  let open: string | null = null;
  let timer: number | undefined;
  let editor: EditorView | null = null;

  const list = h("ul", { class: "script-list" });
  const status = h("p", { class: "save-state", role: "status" });
  const pane = h("div", { class: "editor" });
  const heading = h("h1");
  const remove = h("button", { onClick: () => deleteOpen() }, "Delete");
  const header = h("header", {}, h("div", {}, heading, status), remove);

  const showSaved = (mistake: string | null) => {
    status.textContent = mistake ? `Saved, but it won't run yet: ${mistake}` : "Saved";
    status.classList.toggle("mistake", !!mistake);
  };

  const flush = async () => {
    if (timer === undefined || !open || !editor) return;
    clearTimeout(timer);
    timer = undefined;
    const [name, source] = [open, editor.state.doc.toString()];
    await attempt(async () => showSaved(await api.saveScript(name, source)));
  };

  const show = async (name: string | null) => {
    await flush();
    const source = name === null ? null : await attempt(() => api.readScript(name));
    editor?.destroy();
    editor = null;
    open = source === undefined ? null : name;
    header.hidden = open === null;
    pane.replaceChildren();
    if (open === null) {
      pane.append(h("p", { class: "hint" }, "Choose a script, or make a new one."));
    } else {
      heading.textContent = open;
      status.textContent = "";
      status.classList.remove("mistake");
      editor = new EditorView({
        parent: pane,
        state: EditorState.create({
          doc: source ?? "",
          extensions: [
            basicSetup,
            language,
            keymap.of([indentWithTab]),
            // Nothing is preselected, so that Enter still starts a new line.
            autocompletion({ override: [complete], selectOnOpen: false }),
            EditorView.contentAttributes.of({ "aria-label": "Script" }),
            EditorView.updateListener.of((update) => {
              if (!update.docChanged) return;
              status.textContent = "Saving…";
              status.classList.remove("mistake");
              clearTimeout(timer);
              timer = window.setTimeout(flush, 600);
            }),
          ],
        }),
      });
    }
    renderList();
  };

  const renderList = () => {
    list.replaceChildren(
      ...state.scripts.map((name) =>
        h(
          "li",
          {},
          h(
            "button",
            { class: "plain", "aria-current": name === open, onClick: () => show(name) },
            name,
          ),
        ),
      ),
    );
  };

  const reload = async () => {
    state.scripts = (await attempt(api.listScripts)) ?? state.scripts;
    changed();
  };

  const deleteOpen = async () => {
    const name = open;
    if (!name) return;
    const sure = await confirmDialog(
      `Delete "${name}"?`,
      "The script file is removed for good. Bots already running it carry on.",
      "Delete script",
    );
    if (!sure) return;
    clearTimeout(timer);
    timer = undefined;
    if ((await attempt(async () => (await api.deleteScript(name), true))) !== true) return;
    await reload();
    await show(state.scripts[0] ?? null);
  };

  const create = () => {
    const name = h("input", { required: true, maxlength: 64 });
    const dialog = openDialog(
      "New script",
      h(
        "form",
        {
          onSubmit: async (e: Event) => {
            e.preventDefault();
            const chosen = name.value.trim();
            const made = await attempt(async () => {
              await api.createScript(chosen, NEW_SCRIPT);
              return true;
            });
            if (!made) return;
            dialog.close();
            await reload();
            await show(chosen);
            toast(`Created "${chosen}"`);
          },
        },
        h("label", {}, "Name", name),
        h(
          "div",
          { class: "actions" },
          h("button", { type: "button", onClick: () => dialog.close() }, "Cancel"),
          h("button", { class: "primary" }, "Create script"),
        ),
      ),
    );
  };

  const el = h(
    "section",
    { class: "scripts" },
    h(
      "aside",
      {},
      h("button", { class: "primary", onClick: create }, "New script"),
      list,
      h(
        "p",
        { class: "hint" },
        "Scripts are written in plain English, like Skript. Start typing to see what a bot can do.",
      ),
    ),
    h("div", { class: "script-page" }, header, pane),
  );
  void show(state.scripts[0] ?? null);
  return { el, flush };
}
