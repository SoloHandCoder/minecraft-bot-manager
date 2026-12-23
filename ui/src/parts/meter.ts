import { h } from "../dom";

/** Ten pieces for twenty points, like the hearts and food in the game. */
export function meter(kind: "health" | "food") {
  const bar = h("span", { class: `meter ${kind}`, "aria-hidden": "true" });
  const text = h("span", { class: "amount" });
  const el = h("span", { class: "reading" }, bar, text);
  return {
    el,
    set(points: number) {
      const shown = Math.min(20, Math.max(0, Math.ceil(points)));
      bar.style.setProperty("--filled", `${shown * 5}%`);
      text.textContent = `${shown} of 20`;
      el.classList.toggle("low", shown <= 6);
    },
  };
}
