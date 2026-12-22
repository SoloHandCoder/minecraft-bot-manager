import { openUrl } from "@tauri-apps/plugin-opener";
import { api, type SignInResult } from "./api";
import { attempt, confirmDialog, h, openDialog, toast } from "./dom";
import { state } from "./state";

let pending: { code: string; dialog: HTMLDialogElement } | null = null;

export async function signInFinished(result: SignInResult) {
  const current = pending?.code === result.code ? pending : null;
  current?.dialog.close();
  if (result.account) {
    toast(`Signed in as ${result.account.username}`);
  } else if (current && result.error) {
    // Codes left to run out in the background aren't worth interrupting for.
    toast(result.error);
  }
  state.accounts = (await attempt(api.listAccounts)) ?? state.accounts;
}

export function accountsView(changed: () => void): HTMLElement {
  const signIn = h(
    "button",
    {
      class: "primary",
      onClick: async () => {
        signIn.disabled = true;
        const code = await attempt(api.beginSignIn);
        signIn.disabled = false;
        if (!code) return;
        const dialog = openDialog(
          "Sign in with Microsoft",
          h("p", {}, "Open Microsoft's page and enter this code. This app never sees your password."),
          h("p", { class: "code" }, code.code),
          h("p", { class: "hint" }, "Waiting for you to finish there."),
          h(
            "div",
            { class: "actions" },
            h("button", { type: "button", onClick: () => dialog.close() }, "Close"),
            h(
              "button",
              {
                type: "button",
                class: "primary",
                onClick: () => attempt(() => openUrl(code.url)),
              },
              "Open Microsoft's page",
            ),
          ),
        );
        pending = { code: code.code, dialog };
        dialog.addEventListener("close", () => (pending = null));
      },
    },
    "Sign in with Microsoft",
  );
  return h(
    "section",
    { class: "accounts" },
    h("header", {}, h("h1", {}, "Accounts"), signIn),
    h(
      "p",
      {},
      "Most servers need a Microsoft account that owns Minecraft, one for each bot that is online at the same time. Servers in offline mode only need a username.",
    ),
    state.accounts.length === 0
      ? h("p", { class: "hint" }, "No accounts signed in.")
      : h(
          "ul",
          { class: "panel account-list" },
          ...state.accounts.map((account) =>
            h(
              "li",
              {},
              account.username,
              h(
                "button",
                {
                  onClick: async () => {
                    const sure = await confirmDialog(
                      `Sign out ${account.username}?`,
                      "Bots using this account can't connect until you sign in again.",
                      "Sign out",
                    );
                    if (!sure) return;
                    await attempt(() => api.removeAccount(account.uuid));
                    state.accounts = (await attempt(api.listAccounts)) ?? state.accounts;
                    changed();
                  },
                },
                "Sign out",
              ),
            ),
          ),
        ),
  );
}
