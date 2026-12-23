import { button, h } from "../dom";
import { state } from "../state";

const COMMANDS: [text: string, meaning: string][] = [
  ["help", "List the commands"],
  ["say ", "Send a chat message"],
  ["/", "Run a command on the server"],
  ["connect", "Connect the bots"],
  ["disconnect", "Disconnect the bots"],
  ["run ", "Run a script"],
  ["stop", "Stop every script, or name one"],
  ["bots", "List the bots"],
  ["scripts", "List the scripts"],
  ["clear", "Empty this view"],
];

function suggestions(typed: string): [string, string][] {
  const text = typed.trimStart().toLowerCase();
  if (!text) return [];
  const named = /^(run|stop) /.exec(text)?.[1];
  const all: [string, string][] = named
    ? state.scripts.map((name) => [`${named} ${name}`, ""])
    : COMMANDS;
  return all.filter(([s]) => s.toLowerCase().startsWith(text) && s.toLowerCase() !== text).slice(0, 8);
}

/** The line to write in, with earlier entries on up and down, and suggestions while typing. */
export function consoleInput(send: (text: string) => Promise<boolean>) {
  const history: string[] = [];
  let place = 0;
  let draft = "";
  let options: [string, string][] = [];
  let picked = -1;

  const input = h("input", {
    role: "combobox",
    "aria-label": "Console input",
    "aria-expanded": "false",
    "aria-controls": "console-suggestions",
    "aria-autocomplete": "list",
    autocomplete: "off",
    spellcheck: "false",
    placeholder: "Write to your scripts, or type a command. Try help",
  });
  const list = h("ul", { id: "console-suggestions", role: "listbox", "aria-label": "Commands", hidden: true });

  const pick = (i: number) => {
    picked = i;
    [...list.children].forEach((li, n) => li.setAttribute("aria-selected", String(n === i)));
    if (i < 0) input.removeAttribute("aria-activedescendant");
    else input.setAttribute("aria-activedescendant", `suggestion-${i}`);
  };
  const offer = (found: [string, string][]) => {
    options = found;
    list.hidden = !found.length;
    input.setAttribute("aria-expanded", String(!!found.length));
    list.replaceChildren(
      ...found.map(([text, meaning], i) =>
        h(
          "li",
          {
            id: `suggestion-${i}`,
            role: "option",
            // Before the input loses focus.
            onPointerdown: (e: Event) => {
              e.preventDefault();
              accept(i);
            },
          },
          h("code", {}, text),
          h("span", { class: "sub" }, meaning),
        ),
      ),
    );
    pick(-1);
  };
  const accept = (i: number) => {
    input.value = options[i][0];
    offer(input.value.endsWith(" ") ? suggestions(input.value) : []);
  };
  const recall = (step: number) => {
    const next = Math.min(history.length, Math.max(0, place + step));
    if (next === place) return;
    if (place === history.length) draft = input.value;
    place = next;
    input.value = history[place] ?? draft;
    input.setSelectionRange(input.value.length, input.value.length);
  };

  const submit = async () => {
    const text = input.value.trim();
    if (!text) return;
    if (history.at(-1) !== text) history.push(text);
    place = history.length;
    input.value = "";
    offer([]);
    if (!(await send(text))) input.value ||= text;
  };

  input.addEventListener("input", () => {
    place = history.length;
    offer(suggestions(input.value));
  });
  input.addEventListener("blur", () => offer([]));
  input.addEventListener("keydown", (e) => {
    if (e.isComposing) return;
    const open = options.length > 0;
    if (e.key === "Tab" && open && !e.shiftKey) accept(Math.max(picked, 0));
    else if (e.key === "Escape" && open) offer([]);
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const step = e.key === "ArrowDown" ? 1 : -1;
      if (open) pick(((picked < 0 && step < 0 ? 0 : picked) + step + options.length) % options.length);
      else recall(step);
    } else if (e.key === "Enter") {
      if (picked >= 0) accept(picked);
      else void submit();
    } else return;
    e.preventDefault();
  });

  const el = h(
    "div",
    { class: "console-input" },
    list,
    input,
    button("Send", submit),
  );
  return { el, focus: () => input.focus() };
}
