import type { Snapshot } from "../api";
import { h } from "../dom";
import { plain } from "../state";

// Laid out as in the game: three rows of storage, then the hotbar.
const ORDER = [...Array(27).keys()].map((i) => i + 9).concat([...Array(9).keys()]);
const STEPS: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -9, ArrowDown: 9 };

export function inventory() {
  const reading = h("p", { class: "soft reading-line" });
  const slots = h("div", { class: "slots", role: "list", "aria-label": "Inventory" });
  let current = 0;
  let shown = "";
  let usual = "";

  const cells = ORDER.map((slot, i) => {
    const name = h("span");
    const amount = h("b");
    const cell = h(
      "div",
      { class: slot < 9 ? "slot hotbar" : "slot", role: "listitem", tabindex: i ? -1 : 0 },
      name,
      amount,
    );
    const tell = () => (reading.textContent = cell.getAttribute("aria-label"));
    cell.addEventListener("pointerenter", tell);
    cell.addEventListener("focus", () => {
      cells[current].cell.tabIndex = -1;
      current = i;
      cell.tabIndex = 0;
      tell();
    });
    const back = () => (reading.textContent = usual);
    cell.addEventListener("pointerleave", back);
    cell.addEventListener("blur", back);
    return { slot, cell, name, amount };
  });
  slots.addEventListener("keydown", (e) => {
    const next = current + (STEPS[e.key] ?? 0);
    if (!STEPS[e.key] || !cells[next]) return;
    e.preventDefault();
    cells[next].cell.focus();
  });
  slots.append(...cells.map((c) => c.cell));

  return {
    el: h("section", { class: "inventory" }, h("div", { class: "heading" }, h("h2", {}, "Inventory"), reading), slots),
    update({ inventory: items, held_slot, status }: Snapshot) {
      const key = JSON.stringify([items, held_slot, status]);
      if (key === shown) return;
      shown = key;
      const bySlot = new Map(items.map((i) => [i.slot, i]));
      for (const { slot, cell, name, amount } of cells) {
        const item = bySlot.get(slot);
        const held = slot === held_slot && status === "online";
        name.textContent = item ? plain(item.name) : "";
        amount.textContent = item && item.count > 1 ? String(item.count) : "";
        cell.classList.toggle("full", !!item);
        cell.classList.toggle("held", held);
        const what = item ? `${item.count} ${plain(item.name)}` : "Empty";
        cell.setAttribute("aria-label", held ? `${what}, in hand` : what);
      }
      const used = items.filter((i) => i.slot < 36).length;
      usual = status !== "online" ? "" : used ? `${used} of 36 slots used` : "Nothing in it yet";
      reading.textContent = usual;
    },
  };
}
