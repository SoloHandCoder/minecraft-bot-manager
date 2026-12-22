import type { Account, BotConfig, LogLine, Snapshot } from "./api";

export interface Bot {
  config: BotConfig;
  snapshot: Snapshot;
}

export const state = {
  bots: new Map<string, Bot>(),
  /** Bots ticked in the list, for doing something to several at once. */
  ticked: new Set<string>(),
  scripts: [] as string[],
  accounts: [] as Account[],
  /** Log lines of the bot being looked at. */
  log: [] as LogLine[],
};

export const STATUS_TEXT = {
  offline: "Offline",
  connecting: "Connecting",
  online: "Online",
  reconnecting: "Reconnecting",
} as const;

export function isActive(bot: Bot) {
  return bot.snapshot.status !== "offline";
}

/** "oak_log" as "oak log". */
export function plain(name: string) {
  return name.replaceAll("_", " ");
}
