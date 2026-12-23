import "@fontsource-variable/atkinson-hyperlegible-next/index.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "./styles/base.css";
import "./styles/controls.css";
import "./styles/overlays.css";
import "./styles/bots.css";
import "./styles/bot.css";
import "./styles/log.css";
import "./styles/scripts.css";
import "./styles/settings.css";

import { api } from "./api";
import { button, setText } from "./dom";
import { loadAccounts } from "./load";
import { tabs } from "./nav";
import { botsPage } from "./pages/bots";
import { onLine } from "./pages/bot-view";
import { consolePage } from "./pages/console";
import { scriptsPage } from "./pages/scripts";
import { settingsPage } from "./pages/settings";
import { lookForUpdate } from "./pages/updates";
import { signInFinished } from "./parts/sign-in";
import { attempt } from "./parts/toast";
import { changed, state, watch } from "./state";

const bots = botsPage();
const terminal = consolePage();
const scripts = scriptsPage();
const settings = settingsPage();

const news = button("", () => nav.show("Settings"), { class: "news", hidden: true });
watch(["update"], () => {
  const { update, progress } = state;
  news.hidden = !update && !progress;
  const part = progress?.total ? ` ${Math.floor((progress.downloaded / progress.total) * 100)}%` : "";
  setText(news, progress ? `Updating${part}` : `Version ${update?.version} is available`);
});

const nav = tabs(
  [
    ["Bots", bots],
    ["Console", terminal],
    ["Scripts", scripts],
    ["Settings", settings],
  ],
  news,
  // Pressing Bots again leads back from one bot to all of them.
  (name) => name === "Bots" && bots.showList(),
);

await attempt(async () => {
  await api.onBot((event) => {
    if (event.type === "log") onLine?.(event.bot, event.line);
    else if (event.type === "console") terminal.add(event.line);
    else if (event.type === "scripts") {
      state.globalScripts = event.global;
      changed("scripts");
    } else {
      const bot = state.bots.get(event.snapshot.id);
      if (!bot) return;
      bot.snapshot = event.snapshot;
      changed("bots");
    }
  });
  await api.onSignIn(signInFinished);
  await api.onUpdate((progress) => {
    state.progress = progress;
    changed("update");
  });
});

// Each part shows by itself what it couldn't load.
void bots.load().then(terminal.load);
void attempt(loadAccounts);
void scripts.load();
void settings.load();
void lookForUpdate();
