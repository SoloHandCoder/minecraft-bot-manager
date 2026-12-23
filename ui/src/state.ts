import type {
  Account,
  BotConfig,
  ConsoleLine,
  MinecraftVersion,
  ScriptSettings,
  Settings,
  Snapshot,
  Update,
  UpdateProgress,
} from "./api";

export interface Bot {
  config: BotConfig;
  snapshot: Snapshot;
}

/** What the window knows. After changing it, call `changed` so the pages catch up. */
export const state = {
  bots: new Map<string, Bot>(),
  /** Names of all bots seen, so that lines of a deleted one still say who it was. */
  names: new Map<string, string>(),
  scripts: [] as string[],
  scriptSettings: {} as Record<string, ScriptSettings>,
  /** Running scripts that have one copy for all bots. */
  globalScripts: [] as string[],
  accounts: [] as Account[],
  console: [] as ConsoleLine[],
  settings: null as Settings | null,
  versions: [] as MinecraftVersion[],
  update: null as Update | null,
  progress: null as UpdateProgress | null,
};

export type Topic = "bots" | "scripts" | "accounts" | "settings" | "update";

const watchers = new Map<Topic, Set<() => void>>();
const waiting = new Set<Topic>();

/** Bots report many times a second, so pages are told at most once a frame. */
export function changed(topic: Topic) {
  if (!waiting.size) {
    requestAnimationFrame(() => {
      const calls = new Set([...waiting].flatMap((t) => [...(watchers.get(t) ?? [])]));
      waiting.clear();
      for (const call of calls) call();
    });
  }
  waiting.add(topic);
}

/** Calls back after any of the topics changes, until the signal ends it. */
export function watch(topics: Topic[], call: () => void, signal?: AbortSignal) {
  for (const topic of topics) {
    const set = watchers.get(topic) ?? new Set();
    watchers.set(topic, set.add(call));
    signal?.addEventListener("abort", () => set.delete(call));
  }
}

export function setBots(bots: Bot[]) {
  state.bots = new Map(bots.map((b) => [b.config.id, b]));
  for (const { config } of bots) state.names.set(config.id, config.name);
  changed("bots");
}

export const STATUS_TEXT = {
  offline: "Offline",
  connecting: "Connecting",
  online: "Online",
  reconnecting: "Reconnecting",
} as const;

export const isActive = (bot: Bot) => bot.snapshot.status !== "offline";
export const isOnline = (bot: Bot) => bot.snapshot.status === "online";

export function scriptSettings(name: string): ScriptSettings {
  return state.scriptSettings[name] ?? { mode: "each", auto_start: false };
}

export const botsRunning = (script: string) =>
  [...state.bots.values()].filter((b) => b.snapshot.scripts.includes(script));

/** The name a bot plays under. */
export function playsAs({ login }: BotConfig): string {
  if (login.kind === "offline") return login.username;
  return state.accounts.find((a) => a.uuid === login.account)?.username ?? "A signed-out account";
}

/** "oak_log" as "oak log". */
export const plain = (name: string) => name.replaceAll("_", " ");

export const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
