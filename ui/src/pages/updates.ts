import { api } from "../api";
import { button, h, setText } from "../dom";
import { confirmDialog } from "../parts/dialog";
import { changed, isActive, state, watch } from "../state";

const mb = (bytes: number) => `${(bytes / 1_000_000).toFixed(1)} MB`;

/** Looks for a new version, and gives the reason if that fails. */
export async function lookForUpdate(): Promise<string | null> {
  try {
    state.update = await api.checkUpdate();
    changed("update");
    return null;
  } catch (e) {
    return String(e);
  }
}

/** Finding and installing new versions. */
export function updates() {
  const message = h("p", { role: "status" });
  const notes = h("p", { class: "notes" });
  const bar = h("progress", { "aria-label": "Download" });
  let checked = false;
  let problem = "";
  let installing = false;

  const check = button("Check for updates", async () => {
    problem = "";
    setText(message, "Checking for updates");
    problem = (await lookForUpdate()) ?? "";
    checked = !problem;
    update();
  });
  const install = button("Install", async () => {
    if ([...state.bots.values()].some(isActive)) {
      const sure = await confirmDialog(
        `Install version ${state.update?.version}?`,
        "The app restarts when it is done, so your bots disconnect.",
        "Install",
      );
      if (!sure) return;
    }
    [installing, problem] = [true, ""];
    update();
    try {
      await api.installUpdate();
    } catch (e) {
      problem = String(e);
      installing = false;
      state.progress = null;
      changed("update");
    }
    update();
  }, { class: "primary" });

  function update() {
    const { update: found, progress } = state;
    const busy = installing || !!progress;
    const done = progress?.total && progress.downloaded >= progress.total;
    check.hidden = busy || !!found;
    install.hidden = busy || !found;
    bar.hidden = !busy;
    if (progress?.total) {
      bar.max = progress.total;
      bar.value = progress.downloaded;
    } else bar.removeAttribute("value");
    notes.hidden = !found?.notes;
    setText(notes, found?.notes ?? "");
    message.className = problem ? "problem" : found ? "" : "soft";
    let text = "";
    if (done) text = "Installing. The app restarts in a moment.";
    else if (busy) {
      const size = progress?.total ? ` of ${mb(progress.total)}` : "";
      text = progress ? `Downloading, ${mb(progress.downloaded)}${size}` : "Starting the download";
    } else if (problem) text = problem;
    else if (found) text = `Version ${found.version} is available.`;
    else if (checked) text = "You have the newest version.";
    setText(message, text);
    message.hidden = !text;
  }
  watch(["update"], update);
  update();
  return h("div", { class: "stack" }, message, notes, bar, h("div", { class: "row" }, check, install));
}
