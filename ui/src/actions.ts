import { api } from "./api";
import { toast } from "./parts/toast";
import { type Bot, isActive, isOnline, scriptSettings, state } from "./state";

/** Set by the editor: saves what was typed in the last moment, so that a run uses it. */
export const editor = { flush: async () => true };

const UNSAVED = "The open script couldn't be saved, so nothing was run.";

/** Does something to several bots at once and reports the ones it didn't work for. */
async function forEach(bots: Bot[], work: (bot: Bot) => Promise<unknown>) {
  const results = await Promise.allSettled(bots.map(work));
  const failures = results.flatMap((r, i) =>
    r.status === "rejected" ? [`${bots[i].config.name}: ${r.reason}`] : [],
  );
  if (!failures.length) return;
  const more = failures.length > 5 ? [`And ${failures.length - 5} more.`] : [];
  toast([...failures.slice(0, 5), ...more].join("\n"), "error");
}

export const connect = (bots: Bot[]) =>
  forEach(bots.filter((b) => !isActive(b)), (b) => api.connect(b.config.id));

export const disconnect = (bots: Bot[]) =>
  forEach(bots.filter(isActive), (b) => api.disconnect(b.config.id));

/** Runs a script on these bots, leaving out any that have it running already. */
export async function runOn(bots: Bot[], script: string) {
  if (!(await editor.flush())) return toast(UNSAVED, "error");
  await forEach(
    bots.filter((b) => isOnline(b) && !b.snapshot.scripts.includes(script)),
    (b) => api.runScript(b.config.id, script),
  );
}

export const stopOn = (bots: Bot[], script: string | null) =>
  forEach(
    bots.filter((b) => (script ? b.snapshot.scripts.includes(script) : b.snapshot.scripts.length)),
    (b) => api.stopScript(b.config.id, script),
  );

/** Runs a script the way its own settings say. */
export async function start(script: string) {
  if (!(await editor.flush())) throw UNSAVED;
  await api.startScript(script);
}

export async function stopEverything() {
  const halts = await Promise.allSettled(state.globalScripts.map(api.haltScript));
  await stopOn([...state.bots.values()], null);
  const failed = halts.find((r) => r.status === "rejected");
  if (failed) toast(String(failed.reason), "error");
}

/** Whether pressing Run for this script could do anything now. */
export function canStart(script: string): boolean {
  if (scriptSettings(script).mode === "global") return !state.globalScripts.includes(script);
  return [...state.bots.values()].some((b) => isOnline(b) && !b.snapshot.scripts.includes(script));
}

export const isRunning = (script: string) =>
  state.globalScripts.includes(script) ||
  [...state.bots.values()].some((b) => b.snapshot.scripts.includes(script));
