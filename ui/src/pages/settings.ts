import { openUrl } from "@tauri-apps/plugin-opener";
import { api, type Settings } from "../api";
import { button, type Child, h, setOptions, setText, tick } from "../dom";
import { loadSettings } from "../load";
import { attempt, toast } from "../parts/toast";
import { changed, state, watch } from "../state";
import { updates } from "./updates";

const DOCUMENTATION = "https://solohandcoder.github.io/minecraft-bot-manager/documentation.html";

const entry = (title: string, ...content: Child[]) =>
  h("section", {}, h("h2", {}, title), h("div", { class: "stack" }, ...content));

export function settingsPage() {
  const save = async (change: Partial<Settings>, done: string) => {
    const before = state.settings;
    if (!before) return;
    state.settings = { ...before, ...change };
    const ok = await attempt(async () => (await api.saveSettings(state.settings!), true));
    if (ok) toast(done);
    else state.settings = before;
    changed("settings");
  };

  const version = h("select", {
    "aria-label": "Minecraft version",
    onChange: () => save({ minecraft_version: version.value }, `Bots now use ${version.selectedOptions[0].text}`),
  });
  const only = h("p");
  const versionHint = h("p", { class: "sub" });
  const auto = h("input", {
    type: "checkbox",
    onChange: () =>
      save({ auto_update: auto.checked }, auto.checked ? "Updates install automatically" : "Updates wait until you install them"),
  });
  const appVersion = h("p");
  const folder = h("code", { class: "path" });

  const body = h(
    "div",
    { class: "settings" },
    entry("Minecraft version", version, only, versionHint),
    entry("Updates", appVersion, updates(), tick("Install updates automatically", auto)),
    entry(
      "Data folder",
      h("p", { class: "sub" }, "Your bots, accounts and scripts are kept here."),
      folder,
      h("div", { class: "row" }, button("Open folder", () => attempt(api.openDataDir))),
    ),
    entry(
      "Help",
      h("p", { class: "sub" }, "Everything scripts can do, with examples."),
      h("div", { class: "row" }, button("Open the documentation", () => attempt(() => openUrl(DOCUMENTATION)))),
    ),
  );
  const reason = h("p");
  const problem = h(
    "div",
    { class: "banner", hidden: true },
    reason,
    button("Try again", () => load()),
  );

  const update = () => {
    const { settings, versions } = state;
    const several = versions.length > 1;
    version.hidden = !several;
    only.hidden = several;
    setOptions(version, versions.map((v) => [v.id, v.label]));
    if (settings) version.value = settings.minecraft_version;
    setText(only, versions[0]?.label ?? settings?.minecraft_version ?? "Unknown");
    setText(
      versionHint,
      several
        ? "Choose the version of the servers your bots join, or give a bot its own. It counts from the next time a bot connects. Other versions need Java 17 or newer, download ViaProxy (53 MB) once, and for now only work with bots that join by username."
        : "The version your bots join servers with.",
    );
    auto.checked = settings?.auto_update ?? false;
    auto.disabled = version.disabled = !settings;
  };

  async function load() {
    const results = await Promise.allSettled([loadSettings(), api.appInfo()]);
    const info = results[1];
    if (info.status === "fulfilled") {
      appVersion.textContent = `You have version ${info.value.version}.`;
      folder.textContent = info.value.data_dir;
    }
    appVersion.hidden = folder.hidden = info.status !== "fulfilled";
    const failed = results.find((r) => r.status === "rejected");
    problem.hidden = !failed;
    if (failed) reason.textContent = `Some settings couldn't be loaded: ${failed.reason}`;
    update();
  }

  watch(["settings"], update);
  update();
  return {
    el: h(
      "section",
      { class: "fill", "aria-label": "Settings" },
      h("div", { class: "page" }, h("header", {}, h("h1", {}, "Settings")), problem, body),
    ),
    load,
  };
}
