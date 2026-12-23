import { api } from "./api";
import { changed, setBots, state } from "./state";

/** Loads the bots again. Gives the reason if that fails. */
export async function loadBots(): Promise<string | null> {
  try {
    setBots(await api.listBots());
    return null;
  } catch (e) {
    return String(e);
  }
}

export async function loadAccounts() {
  state.accounts = await api.listAccounts();
  changed("accounts");
}

export async function loadScripts() {
  const [scripts, settings, running] = await Promise.all([
    api.listScripts(),
    api.scriptSettings(),
    api.globalScripts(),
  ]);
  state.scripts = scripts;
  state.scriptSettings = settings;
  state.globalScripts = running;
  changed("scripts");
}

export async function loadSettings() {
  const [settings, versions] = await Promise.all([api.getSettings(), api.minecraftVersions()]);
  state.settings = settings;
  state.versions = versions;
  changed("settings");
}
