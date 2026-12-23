export type Child = Node | string | null | false | undefined;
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

const off = (el: Element) => el.getAttribute("aria-disabled") === "true";

/**
 * Turns a button on or off. It stays focusable when off, so that keyboard
 * users don't lose their place each time a bot changes.
 */
export function enable(button: HTMLButtonElement, on: boolean) {
  const value = on ? "false" : "true";
  if (button.getAttribute("aria-disabled") !== value) button.setAttribute("aria-disabled", value);
}

/** A button that ignores presses while its work is still going on. */
export function button(
  label: string,
  work: () => unknown,
  props: Props = {},
): HTMLButtonElement {
  const el = h("button", { type: "button", ...props }, label);
  el.addEventListener("click", async () => {
    if (off(el) || el.ariaBusy === "true") return;
    el.ariaBusy = "true";
    try {
      await work();
    } finally {
      el.ariaBusy = null;
    }
  });
  return el;
}

/** A form that sends once at a time, and not while its button is off. */
export function form(
  props: Props,
  submit: HTMLButtonElement,
  work: () => unknown,
  ...children: Child[]
): HTMLFormElement {
  submit.type = "submit";
  return h(
    "form",
    {
      ...props,
      onSubmit: async (e: Event) => {
        e.preventDefault();
        if (off(submit) || submit.ariaBusy === "true") return;
        submit.ariaBusy = "true";
        try {
          await work();
        } finally {
          submit.ariaBusy = null;
        }
      },
    },
    ...children,
  );
}

/** Changes text only when it differs, which keeps selections and screen readers calm. */
export function setText(el: Element, text: string) {
  if (el.textContent !== text) el.textContent = text;
}

/** Fills a select, keeping what was chosen if it is still there. */
export function setOptions(select: HTMLSelectElement, options: [value: string, label: string][]) {
  const key = JSON.stringify(options);
  if (select.dataset.options === key) return;
  select.dataset.options = key;
  const chosen = select.value;
  select.replaceChildren(...options.map(([value, label]) => h("option", { value }, label)));
  if (options.some(([value]) => value === chosen)) select.value = chosen;
}

/** A tick box with its label. */
export function tick(label: string, input: HTMLInputElement, hint?: Node) {
  return h("label", { class: "tick" }, input, h("span", {}, label, hint));
}
