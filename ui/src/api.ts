import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Login =
  | { kind: "offline"; username: string }
  | { kind: "microsoft"; account: string };

export interface BotConfig {
  id: string;
  name: string;
  server: string;
  login: Login;
  auto_reconnect: boolean;
}

export type Status = "offline" | "connecting" | "online" | "reconnecting";

export interface Snapshot {
  id: string;
  status: Status;
  detail: string | null;
  health: number;
  food: number;
  level: number;
  position: [number, number, number] | null;
  dimension: string | null;
  players: string[];
  inventory: { slot: number; name: string; count: number }[];
  held_slot: number;
  script: string | null;
}

export interface LogLine {
  at: number;
  kind: "info" | "chat" | "script" | "error";
  text: string;
}

export interface Account {
  uuid: string;
  username: string;
}

export interface SignInResult {
  code: string;
  account: Account | null;
  error: string | null;
}

export type QuickAction =
  | { kind: "go_to"; x: number; y: number; z: number }
  | { kind: "follow"; player: string };

type BotEvent =
  | { type: "snapshot"; snapshot: Snapshot }
  | { type: "log"; bot: string; line: LogLine };

export const api = {
  listBots: () => invoke<{ config: BotConfig; snapshot: Snapshot }[]>("list_bots"),
  saveBot: (config: BotConfig) => invoke<BotConfig>("save_bot", { config }),
  deleteBot: (id: string) => invoke<void>("delete_bot", { id }),
  connect: (id: string) => invoke<void>("connect", { id }),
  disconnect: (id: string) => invoke<void>("disconnect", { id }),
  chat: (id: string, message: string) => invoke<void>("chat", { id, message }),
  botLog: (id: string) => invoke<LogLine[]>("bot_log", { id }),
  runScript: (id: string, name: string) => invoke<void>("run_script", { id, name }),
  stopScript: (id: string) => invoke<void>("stop_script", { id }),
  quickAction: (id: string, action: QuickAction) =>
    invoke<void>("quick_action", { id, action }),
  listScripts: () => invoke<string[]>("list_scripts"),
  readScript: (name: string) => invoke<string>("read_script", { name }),
  createScript: (name: string, source: string) =>
    invoke<void>("create_script", { name, source }),
  saveScript: (name: string, source: string) =>
    invoke<string | null>("save_script", { name, source }),
  deleteScript: (name: string) => invoke<void>("delete_script", { name }),
  listAccounts: () => invoke<Account[]>("list_accounts"),
  removeAccount: (uuid: string) => invoke<void>("remove_account", { uuid }),
  beginSignIn: () => invoke<{ code: string; url: string }>("begin_sign_in"),
  onBot: (handler: (event: BotEvent) => void) =>
    listen<BotEvent>("bot", (e) => handler(e.payload)),
  onSignIn: (handler: (result: SignInResult) => void) =>
    listen<SignInResult>("sign-in", (e) => handler(e.payload)),
};
