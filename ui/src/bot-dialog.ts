import { api, type BotConfig, type Login } from "./api";
import { attempt, h, openDialog } from "./dom";
import { state } from "./state";

/** Adds a bot, or edits the given one. Calls back once it is saved. */
export function botDialog(existing: BotConfig | null, saved: (config: BotConfig) => void) {
  const login = existing?.login;
  const name = h("input", { required: true, maxlength: 40, value: existing?.name ?? "" });
  const server = h("input", {
    required: true,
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
    title: "Letters, numbers and _, up to 16 characters",
    value: login?.kind === "offline" ? login.username : "",
  });
  const account = h(
    "select",
    {},
    ...state.accounts.map((a) => h("option", { value: a.uuid }, a.username)),
  );
  if (login?.kind === "microsoft") account.value = login.account;
  const reconnect = h("input", {
    type: "checkbox",
    checked: existing?.auto_reconnect ?? true,
  });

  const usernameField = h("label", {}, "Username", username);
  const accountField = h("label", {}, "Account", account);
  const noAccounts = h(
    "p",
    { class: "hint" },
    "No accounts yet. Sign in under Accounts first, then come back here.",
  );
  const submit = h("button", { class: "primary" }, existing ? "Save changes" : "Add bot");
  const showLogin = () => {
    const offline = kind.value === "offline";
    const missing = !offline && state.accounts.length === 0;
    usernameField.hidden = !offline;
    username.required = offline;
    accountField.hidden = offline || missing;
    noAccounts.hidden = !missing;
    submit.disabled = missing;
  };
  kind.addEventListener("change", showLogin);
  showLogin();

  const form = h(
    "form",
    {
      onSubmit: async (e: Event) => {
        e.preventDefault();
        const chosen: Login =
          kind.value === "offline"
            ? { kind: "offline", username: username.value }
            : { kind: "microsoft", account: account.value };
        const config = await attempt(() =>
          api.saveBot({
            id: existing?.id ?? "",
            name: name.value,
            server: server.value,
            login: chosen,
            auto_reconnect: reconnect.checked,
          }),
        );
        if (config) {
          dialog.close();
          saved(config);
        }
      },
    },
    h("label", {}, "Name in this app", name),
    h("label", {}, "Server", server),
    h("label", {}, "Sign in with", kind),
    usernameField,
    accountField,
    noAccounts,
    h("label", { class: "check" }, reconnect, "Reconnect when the connection is lost"),
    h(
      "div",
      { class: "actions" },
      h("button", { type: "button", onClick: () => dialog.close() }, "Cancel"),
      submit,
    ),
  );
  const dialog = openDialog(existing ? `Edit ${existing.name}` : "Add a bot", form);
}
