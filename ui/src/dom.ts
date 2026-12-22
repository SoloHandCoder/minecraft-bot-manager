type Child = Node | string | null | false | undefined;
type Props = Record<string, unknown>;

/** Creates an element. Text is never parsed as HTML, since much of it comes from game servers. */
export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Props = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === null || value === false) continue;
    if (key.startsWith("on")) {
      el.addEventListener(key.slice(2).toLowerCase(), value as EventListener);
    } else if (key === "value" || key === "checked" || key === "disabled") {
      (el as unknown as Props)[key] = value;
    } else {
      el.setAttribute(key, value === true ? "" : String(value));
    }
  }
  el.append(...children.filter((c): c is Node | string => c != null && c !== false));
  return el;
}

let toastTimer: number | undefined;

export function toast(message: string) {
  let el = document.querySelector<HTMLElement>(".toast");
  if (!el) {
    el = h("div", { class: "toast", role: "status" });
    document.body.append(el);
  }
  el.textContent = message;
  el.classList.add("shown");
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => el.classList.remove("shown"), 6000);
}

/** Runs something that can fail and shows the reason if it does. */
export async function attempt<T>(work: () => Promise<T>): Promise<T | undefined> {
  try {
    return await work();
  } catch (e) {
    toast(String(e));
    return undefined;
  }
}

/** Opens a dialog that removes itself once closed. */
export function openDialog(title: string, ...content: Child[]): HTMLDialogElement {
  const dialog = h(
    "dialog",
    { "aria-label": title, onClose: () => dialog.remove() },
    h("h2", {}, title),
    ...content,
  );
  document.body.append(dialog);
  dialog.showModal();
  return dialog;
}

export function confirmDialog(title: string, body: string, action: string): Promise<boolean> {
  return new Promise((resolve) => {
    let answer = false;
    const dialog = openDialog(
      title,
      h("p", {}, body),
      h(
        "div",
        { class: "actions" },
        h("button", { type: "button", onClick: () => dialog.close() }, "Cancel"),
        h(
          "button",
          {
            type: "button",
            class: "danger",
            onClick: () => {
              answer = true;
              dialog.close();
            },
          },
          action,
        ),
      ),
    );
    dialog.addEventListener("close", () => resolve(answer));
  });
}
