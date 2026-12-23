import { api, type BotConfig, type Login } from "../api";
import { button, enable, h, setOptions, tick } from "../dom";
import { loadBots } from "../load";
import { formDialog } from "../parts/dialog";
import { signIn } from "../parts/sign-in";
import { state, watch } from "../state";

/** Adds a bot, or changes the given one. Calls back once it is saved. */
export function botDialog(existing: BotConfig | null, saved: (config: BotConfig) => void) {
  const login = existing?.login;
  const name = h("input", { required: true, maxlength: 40, autofocus: true, value: existing?.name ?? "" });
  const server = h("input", {
    required: true,
    spellcheck: "false",
    placeholder: "play.example.com or localhost:25565",
    value: existing?.server ?? "",
  });
  const kind = h(
    "select",
    {},
    h("option", { value: "offline" }, "Username only (offline-mode server)"),
    h("option", { value: "microsoft" }, "Microsoft account"),
  );
  kind.value = login?.kind ?? "offline";
  const username = h("input", {
    maxlength: 16,
    pattern: "[A-Za-z0-9_]{1,16}",
    spellcheck: "false",
    title: "Letters, numbers and _, up to 16 characters",
    value: login?.kind === "offline" ? login.username : "",
  });
  const account = h("select");
  const reconnect = h("input", { type: "checkbox", checked: existing?.auto_reconnect ?? true });
  const version = h(
    "select",
    {},
    h("option", { value: "" }, `The one from Settings (${state.versions.find((v) => v.id === state.settings?.minecraft_version)?.label ?? "default"})`),
    ...state.versions.map((v) => h("option", { value: v.id }, v.label)),
  );
  version.value = existing?.minecraft_version ?? "";

  const usernameField = h("label", {}, "Username", username);
  const accountField = h("label", {}, "Account", account);
  const noAccounts = h(
    "div",
    { class: "aside" },
    h("p", {}, "No Microsoft accounts yet."),
    button("Sign in with Microsoft", signIn),
  );
  const submit = h("button", { class: "primary" }, existing ? "Save changes" : "Add bot");

  const update = () => {
    const offline = kind.value === "offline";
    const missing = !offline && !state.accounts.length;
    setOptions(account, state.accounts.map((a) => [a.uuid, a.username]));
    usernameField.hidden = !offline;
    username.disabled = !offline;
    username.required = offline;
    accountField.hidden = offline || missing;
    noAccounts.hidden = !missing;
    enable(submit, !missing);
  };
  kind.addEventListener("change", update);
  update();
  if (login?.kind === "microsoft") account.value = login.account;

  const dialog = formDialog({
    title: existing ? `Edit ${existing.name}` : "Add a bot",
    submit,
    fields: [
      h("label", {}, "Name in this app", name),
      h("label", {}, "Server", server),
      state.versions.length > 1 && h("label", {}, "Minecraft version", version),
      h("label", {}, "Sign in with", kind),
      usernameField,
      accountField,
      noAccounts,
      tick("Reconnect when the connection is lost", reconnect),
    ],
    work: async () => {
      const chosen: Login =
        kind.value === "offline"
          ? { kind: "offline", username: username.value }
          : { kind: "microsoft", account: account.value };
      const config = await api.saveBot({
        id: existing?.id ?? "",
        name: name.value,
        server: server.value,
        login: chosen,
        auto_reconnect: reconnect.checked,
        minecraft_version: version.value || null,
      });
      const error = await loadBots();
      if (error) throw error;
      saved(config);
    },
  });
  const closed = new AbortController();
  dialog.addEventListener("close", () => closed.abort());
  watch(["accounts"], update, closed.signal);
}
