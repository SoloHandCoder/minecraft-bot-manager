import { api } from "../api";
import { canStart, connect, disconnect, isRunning, runOn, start, stopEverything, stopOn } from "../actions";
import { button, enable, h, setOptions } from "../dom";
import { type Bot, isActive, isOnline, scriptSettings, state, watch } from "../state";
import { attempt } from "./toast";

/**
 * The buttons that start and stop bots and scripts, for the bots given by
 * `chosen`, or for everything if it gives null.
 */
export function controls(chosen: () => Bot[] | null) {
  const bots = () => chosen() ?? [...state.bots.values()];
  const script = h("select", { "aria-label": "Script" });

  const connectButton = button("Connect", () => connect(bots()));
  const disconnectButton = button("Disconnect", () => disconnect(bots()));
  const run = button("Run", () =>
    chosen() ? runOn(bots(), script.value) : attempt(() => start(script.value)),
  );
  const stop = button("Stop", () =>
    chosen() ? stopOn(bots(), script.value) : attempt(() => api.haltScript(script.value)),
  );
  const stopAll = button("Stop all scripts", () => (chosen() ? stopOn(bots(), null) : stopEverything()));

  const update = () => {
    const some = chosen();
    const list = bots();
    enable(connectButton, list.some((b) => !isActive(b)));
    enable(disconnectButton, list.some(isActive));
    setOptions(
      script,
      state.scripts.length
        ? state.scripts.map((name) => {
            const once = !some && scriptSettings(name).mode === "global";
            return [name, once ? `${name} (once, for all bots)` : name];
          })
        : [["", "No scripts yet"]],
    );
    script.disabled = !state.scripts.length;
    const name = script.value;
    const has = (b: Bot) => b.snapshot.scripts.includes(name);
    enable(run, !!name && (some ? list.some((b) => isOnline(b) && !has(b)) : canStart(name)));
    enable(stop, !!name && (some ? list.some(has) : isRunning(name)));
    enable(
      stopAll,
      list.some((b) => b.snapshot.scripts.length > 0) || (!some && state.globalScripts.length > 0),
    );
  };
  script.addEventListener("change", update);
  watch(["bots", "scripts"], update);

  const el = h(
    "div",
    { class: "controls" },
    h("div", { class: "group" }, connectButton, disconnectButton),
    h("div", { class: "group" }, script, run, stop, stopAll),
  );
  return { el, update };
}
