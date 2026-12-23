import { h, setText } from "./dom";
import { isOnline, state, watch } from "./state";

export interface Page {
  el: HTMLElement;
  shown?(): void;
  left?(): void;
}

/** The tabs at the top and the page below them. Pages are kept, so each stays as it was left. */
export function tabs(pages: [name: string, page: Page][], extra: Node, again: (name: string) => void) {
  const main = h("main");
  const mark = h("span", { class: "mark" });
  let current = -1;

  const buttons = pages.map(([name], i) =>
    h("button", { type: "button", title: `Ctrl+${i + 1}`, onClick: () => show(i) }, name),
  );
  const place = () => {
    const el = buttons[current];
    mark.style.width = `${el.offsetWidth}px`;
    mark.style.transform = `translateX(${el.offsetLeft}px)`;
  };
  const show = (i: number) => {
    if (i === current) return again(pages[i][0]);
    pages[current]?.[1].left?.();
    buttons[current]?.removeAttribute("aria-current");
    current = i;
    buttons[i].setAttribute("aria-current", "page");
    pages.forEach(([, page], n) => (page.el.hidden = n !== i));
    place();
    pages[i][1].shown?.();
  };
  addEventListener("resize", place);
  void document.fonts.ready.then(place);
  addEventListener("keydown", (e) => {
    const i = Number(e.key) - 1;
    if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || !pages[i]) return;
    if (document.querySelector("dialog[open]")) return;
    e.preventDefault();
    show(i);
  });

  const online = h("p", { class: "online" });
  const count = () => {
    const bots = [...state.bots.values()];
    const on = bots.filter(isOnline).length;
    online.hidden = !bots.length;
    online.classList.toggle("some", on > 0);
    setText(online, `${on} of ${bots.length} online`);
  };
  watch(["bots"], count);
  count();

  main.append(...pages.map(([, page]) => page.el));
  document
    .querySelector("#app")!
    .append(
      h("div", { class: "top" }, h("nav", { "aria-label": "Main" }, ...buttons, mark), extra, online),
      main,
    );
  show(0);
  return { show: (name: string) => show(pages.findIndex(([n]) => n === name)) };
}
