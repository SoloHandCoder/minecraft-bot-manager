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
  /** null: the version from Settings. */
  minecraft_version: string | null;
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
  /** Names of the scripts running on this bot, quick actions included. */
  scripts: string[];
}

export interface LogLine {
  at: number;
  kind: "info" | "chat" | "script" | "error";
  text: string;
  script: string | null;
}

export interface ConsoleLine {
  at: number;
  kind: LogLine["kind"] | "input";
  text: string;
  /** null: about the app, or a script that runs once for all bots. */
  bot: string | null;
  script: string | null;
}

export interface ScriptSettings {
  /** "each": a copy on every connected bot. "global": one copy for all bots. */
  mode: "each" | "global";
  auto_start: boolean;
}

export interface Settings {
  minecraft_version: string;
  auto_update: boolean;
}

export interface MinecraftVersion {
  id: string;
  label: string;
}

export interface Update {
  version: string;
  notes: string;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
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
  | { type: "log"; bot: string; line: LogLine }
  | { type: "console"; line: ConsoleLine }
  | { type: "scripts"; global: string[] };

export const api = {
  listBots: () => invoke<{ config: BotConfig; snapshot: Snapshot }[]>("list_bots"),
  saveBot: (config: BotConfig) => invoke<BotConfig>("save_bot", { config }),
  deleteBot: (id: string) => invoke<void>("delete_bot", { id }),
  connect: (id: string) => invoke<void>("connect", { id }),
  disconnect: (id: string) => invoke<void>("disconnect", { id }),
  chat: (id: string, message: string) => invoke<void>("chat", { id, message }),
  botLog: (id: string) => invoke<LogLine[]>("bot_log", { id }),
  runScript: (id: string, name: string) => invoke<void>("run_script", { id, name }),
  /** Without a name, stops every script on that bot. */
  stopScript: (id: string, name: string | null) => invoke<void>("stop_script", { id, name }),
  /** Runs it the way its settings say: on every connected bot, or once for all. */
  startScript: (name: string) => invoke<void>("start_script", { name }),
  /** Stops it everywhere. */
  haltScript: (name: string) => invoke<void>("halt_script", { name }),
  globalScripts: () => invoke<string[]>("global_scripts"),
  scriptSettings: () => invoke<Record<string, ScriptSettings>>("script_settings"),
  saveScriptSettings: (name: string, settings: ScriptSettings) =>
    invoke<void>("save_script_settings", { name, settings }),
  consoleLog: () => invoke<ConsoleLine[]>("console_log"),
  /** Without a bot, it goes to all of them. */
  consoleInput: (bot: string | null, text: string) =>
    invoke<void>("console_input", { bot, text }),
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
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  minecraftVersions: () => invoke<MinecraftVersion[]>("minecraft_versions"),
  appInfo: () => invoke<{ version: string; data_dir: string }>("app_info"),
  openDataDir: () => invoke<void>("open_data_dir"),
  checkUpdate: () => invoke<Update | null>("check_update"),
  /** Restarts the app once it is installed. */
  installUpdate: () => invoke<void>("install_update"),
  onUpdate: (handler: (progress: UpdateProgress) => void) =>
    listen<UpdateProgress>("update", (e) => handler(e.payload)),
  onBot: (handler: (event: BotEvent) => void) =>
    listen<BotEvent>("bot", (e) => handler(e.payload)),
  onSignIn: (handler: (result: SignInResult) => void) =>
    listen<SignInResult>("sign-in", (e) => handler(e.payload)),
};
