import { api, type ScriptSettings } from "../api";
import { h, setText, tick } from "../dom";
import { attempt } from "../parts/toast";
import { changed, scriptSettings, state } from "../state";

const MODES: [ScriptSettings["mode"], string][] = [
  ["each", "On every bot"],
  ["global", "Once, for all bots"],
];
const MEANING = {
  each: "Every connected bot runs its own copy.",
  global: "One copy hears the events of every bot. Say in the script which bot you mean.",
};
const STARTS = {
  each: "On each bot, once it connects.",
  global: "When the app opens.",
};

/** How a script runs: a copy for each bot or one for all, and whether it starts by itself. */
export function scriptOptions() {
  let name = "";
  const save = async (change: Partial<ScriptSettings>) => {
    const [script, before] = [name, scriptSettings(name)];
    const settings = { ...before, ...change };
    const put = (value: ScriptSettings) => {
      state.scriptSettings[script] = value;
      changed("scripts");
    };
    put(settings);
    const ok = await attempt(async () => (await api.saveScriptSettings(script, settings), true));
    if (!ok) put(before);
  };

  const radios = MODES.map(([mode, label]) => {
    const input = h("input", { type: "radio", name: "mode", value: mode, onChange: () => save({ mode }) });
    return { mode, input, el: h("label", {}, input, label) };
  });
  const meaning = h("p", { class: "sub" });
  const auto = h("input", { type: "checkbox", onChange: () => save({ auto_start: auto.checked }) });
  const starts = h("span", { class: "sub" });

  return {
    el: h(
      "div",
      { class: "script-options" },
      h(
        "div",
        {},
        h("div", { class: "segments", role: "radiogroup", "aria-label": "Where it runs" }, ...radios.map((r) => r.el)),
        meaning,
      ),
      tick("Start by itself", auto, starts),
    ),
    update(script: string) {
      name = script;
      const { mode, auto_start } = scriptSettings(script);
      for (const r of radios) r.input.checked = r.mode === mode;
      auto.checked = auto_start;
      setText(meaning, MEANING[mode]);
      setText(starts, STARTS[mode]);
    },
  };
}
