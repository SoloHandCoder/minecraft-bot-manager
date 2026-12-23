import { button, h } from "../dom";

let timer: number | undefined;
let el: HTMLElement | undefined;
let text: HTMLElement;

const hide = () => el?.classList.remove("shown");

/** Shows a message at the top for a while. Errors stay longer. */
export function toast(message: string, kind: "done" | "error" = "done") {
  if (!el) {
    text = h("p", { role: "status" });
    el = h("div", { class: "toast" }, text, button("Dismiss", hide, { class: "quiet" }));
    el.addEventListener("pointerenter", () => clearTimeout(timer));
    document.body.append(el);
  }
  text.textContent = message;
  el.classList.toggle("error", kind === "error");
  el.classList.add("shown");
  clearTimeout(timer);
  timer = window.setTimeout(hide, kind === "error" ? 12000 : 4000);
}

/** Runs something that can fail, and shows the reason if it does. */
export async function attempt<T>(work: () => Promise<T>): Promise<T | undefined> {
  try {
    return await work();
  } catch (e) {
    toast(String(e), "error");
    return undefined;
  }
}

/** The same, for work without a result: whether it went well. */
export const succeeds = async (work: () => Promise<unknown>) =>
  (await attempt(async () => (await work(), true))) === true;
