import type { ConsoleLine } from "../api";
import { button, h } from "../dom";
import { count, state } from "../state";

export const MAX_LINES = 5000;
const COLOURS = 8;

const clock = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hourCycle: "h23",
});
const full = new Intl.DateTimeFormat(undefined, { dateStyle: "full", timeStyle: "medium" });

/** Each bot keeps one colour, so its lines can be told apart at a glance. */
function colourOf(bot: string) {
  return [...state.names.keys()].indexOf(bot) % COLOURS;
}

function who(line: ConsoleLine) {
  if (line.bot) {
    const name = state.names.get(line.bot) ?? "Deleted bot";
    return h("b", { "data-colour": colourOf(line.bot), title: name }, name);
  }
  const name = line.kind === "input" ? "You" : (line.script ?? "App");
  return h("b", { title: name }, name);
}

/** Lines loaded, and the ones that arrived meanwhile, some of which may be in both. */
export function joined<T extends { at: number; text: string }>(loaded: T[], late: T[]): T[] {
  const key = (l: T) => `${l.at} ${l.text}`;
  const known = new Set(loaded.slice(-late.length * 4).map(key));
  return [...loaded, ...late.filter((l) => !known.has(key(l)))];
}

interface Options {
  label: string;
  /** Shown while there are no lines. */
  empty: string;
  /** Whether lines say which bot they are about. */
  named: boolean;
}

/** A list of lines that follows the newest one unless the reader has scrolled up. */
export function logView({ label, empty, named }: Options) {
  const list = h("div", { class: "lines" });
  const hint = h("p", { class: "hint" }, empty);
  const scroller = h(
    "div",
    { class: "scroller", tabindex: 0, role: "log", "aria-label": label },
    hint,
    list,
  );
  const newest = button("", () => follow(), { class: "newest", hidden: true });
  const el = h("div", { class: named ? "log named" : "log" }, scroller, newest);

  let following = true;
  let missed = 0;
  let queue: ConsoleLine[] = [];
  /** The latest chat rows by their text. */
  const heard = new Map<string, { at: number; bots: string[]; row: HTMLElement }>();

  const toEnd = () => (scroller.scrollTop = scroller.scrollHeight);
  const follow = () => {
    following = true;
    missed = 0;
    newest.hidden = true;
    toEnd();
  };
  scroller.addEventListener("scroll", () => {
    if (!scroller.clientHeight) return;
    following = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 30;
    if (following) {
      missed = 0;
      newest.hidden = true;
    }
  });
  new ResizeObserver(() => following && toEnd()).observe(scroller);

  const row = (line: ConsoleLine, fresh: boolean) =>
    h(
      "p",
      { class: `line ${line.kind}${fresh ? " fresh" : ""}` },
      h("time", { title: full.format(line.at) }, clock.format(line.at)),
      named && who(line),
      h("span", { title: line.script ? `From "${line.script}"` : undefined }, line.text),
    );

  /** Bots on one server hear the same chat. Adds such a line to the row it already has. */
  const repeated = ({ bot, kind, text, at }: ConsoleLine) => {
    const row = kind === "chat" ? heard.get(text) : undefined;
    if (!row || !bot || row.bots.includes(bot) || Math.abs(at - row.at) > 2000) return false;
    row.bots.push(bot);
    const name = row.row.querySelector("b")!;
    const names = row.bots.map((b) => state.names.get(b) ?? "Deleted bot");
    name.textContent = `${names[0]} +${names.length - 1}`;
    name.title = `Heard by ${names.join(", ")}`;
    return true;
  };

  /** Gives the number of rows added. */
  const append = (lines: ConsoleLine[], fresh: boolean) => {
    const rows: HTMLElement[] = [];
    for (const line of lines) {
      if (named && repeated(line)) continue;
      const el = row(line, fresh);
      rows.push(el);
      if (line.kind !== "chat" || !line.bot) continue;
      heard.delete(line.text);
      heard.set(line.text, { at: line.at, bots: [line.bot], row: el });
      if (heard.size > 50) heard.delete(heard.keys().next().value!);
    }
    list.append(...rows);
    // Removing lines above would move what someone is reading, so that waits a while.
    let extra = list.childElementCount - (following ? MAX_LINES : MAX_LINES * 2);
    while (extra-- > 0) list.firstElementChild!.remove();
    hint.hidden = list.childElementCount > 0;
    return rows.length;
  };

  const flush = () => {
    const lines = queue.slice(-MAX_LINES);
    queue = [];
    if (!lines.length) return;
    const added = append(lines, lines.length < 4 && following);
    if (following) return toEnd();
    if (!added) return;
    missed += added;
    newest.textContent = count(missed, "new line");
    newest.hidden = false;
  };

  return {
    el,
    /** Replaces everything. */
    set(lines: ConsoleLine[], whenEmpty = empty) {
      queue = [];
      hint.textContent = whenEmpty;
      heard.clear();
      list.replaceChildren();
      append(lines.slice(-MAX_LINES), false);
      follow();
    },
    add(line: ConsoleLine) {
      if (queue.push(line) === 1) requestAnimationFrame(flush);
    },
    follow,
  };
}
