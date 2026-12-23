import { openUrl } from "@tauri-apps/plugin-opener";
import { api, type SignInResult } from "../api";
import { button, h } from "../dom";
import { loadAccounts } from "../load";
import { openDialog } from "./dialog";
import { attempt, toast } from "./toast";

let pending: { code: string; dialog: HTMLDialogElement } | null = null;

/** Called by the app when a code was used, or ran out. */
export async function signInFinished(result: SignInResult) {
  const current = pending?.code === result.code ? pending : null;
  current?.dialog.close();
  if (result.account) toast(`Signed in as ${result.account.username}`);
  // Codes left to run out in the background aren't worth interrupting for.
  else if (current && result.error) toast(result.error, "error");
  await attempt(loadAccounts);
}

/** Shows a code to enter on Microsoft's page. */
export async function signIn() {
  const reply = await attempt(api.beginSignIn);
  if (!reply) return;
  const copy = button("Copy code", () =>
    attempt(async () => {
      await navigator.clipboard.writeText(reply.code);
      copy.textContent = "Copied";
    }),
  );
  const dialog = openDialog(
    "Sign in with Microsoft",
    h("p", {}, "Open Microsoft's page and enter this code. This app never sees your password."),
    h("div", { class: "code" }, h("output", { "aria-label": "Code" }, reply.code), copy),
    h("p", { class: "soft", role: "status" }, "This closes by itself once you finish there."),
    h(
      "div",
      { class: "actions" },
      button("Close", () => dialog.close()),
      button("Open Microsoft's page", () => attempt(() => openUrl(reply.url)), {
        class: "primary",
        autofocus: true,
      }),
    ),
  );
  pending = { code: reply.code, dialog };
  dialog.addEventListener("close", () => {
    if (pending?.dialog === dialog) pending = null;
  });
}
