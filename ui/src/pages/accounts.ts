import { api, type Account } from "../api";
import { button, h } from "../dom";
import { loadAccounts } from "../load";
import { confirmDialog } from "../parts/dialog";
import { signIn } from "../parts/sign-in";
import { attempt } from "../parts/toast";
import { state, watch } from "../state";

function usedBy(account: Account) {
  const names = [...state.bots.values()]
    .filter(({ config: { login } }) => login.kind === "microsoft" && login.account === account.uuid)
    .map((b) => b.config.name);
  return names.length ? `Used by ${names.join(", ")}` : "Not used by any bot";
}

async function remove(account: Account) {
  const sure = await confirmDialog(
    `Remove ${account.username}?`,
    "Bots using this account can't connect until you sign in with it again.",
    "Remove account",
  );
  if (!sure) return;
  await attempt(async () => {
    await api.removeAccount(account.uuid);
    await loadAccounts();
  });
}

/** The Microsoft accounts, below the list of bots. */
export function accounts() {
  const list = h("ul", { class: "account-list" });
  let shown = "";
  const update = () => {
    const entries = state.accounts.map((a) => ({ account: a, use: usedBy(a) }));
    const key = JSON.stringify(entries);
    if (key === shown) return;
    shown = key;
    list.hidden = !entries.length;
    list.replaceChildren(
      ...entries.map(({ account, use }) =>
        h(
          "li",
          {},
          h("div", {}, h("strong", {}, account.username), h("span", { class: "sub" }, use)),
          button("Remove", () => remove(account), { "aria-label": `Remove ${account.username}` }),
        ),
      ),
    );
  };
  watch(["accounts", "bots"], update);
  update();
  return h(
    "section",
    { class: "accounts" },
    h(
      "header",
      {},
      h(
        "div",
        {},
        h("h2", {}, "Microsoft accounts"),
        h(
          "p",
          { class: "soft" },
          "Most servers need an account that owns Minecraft, one for each bot online at the same time. Servers in offline mode only need a username.",
        ),
      ),
      button("Sign in with Microsoft", signIn),
    ),
    list,
  );
}
