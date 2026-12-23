// Searching and filtering on the documentation page. The address keeps what was
// searched for, so it can be shared.
const root = document.documentElement;
const $ = (selector, from = document) => from.querySelector(selector);
const $$ = (selector, from = document) => [...from.querySelectorAll(selector)];
root.classList.add("ready");

const search = $("#search");
const list = $("#entries");
const buttons = $$("aside button");
const chosen = { type: "", addon: "" };

const clean = (text) => text.toLowerCase().replace(/\s+/g, " ").trim();
const entries = $$(".entry").map((el, order) => ({
  el,
  order,
  title: clean($("h2 a", el).textContent),
  // Patterns are searched without their signs, so "go to" finds "(go|walk) (to|towards)".
  pattern: clean($(".pattern", el).textContent.replace(/[[\]()|%]/g, " ")),
  text: clean([".about", "dl", "h2 small"].map((s) => $(s, el)?.textContent ?? "").join(" ")),
}));

/** How well an entry fits: 0 is not at all. */
function score(entry, words, phrase) {
  if (!words.length) return 1;
  let total = 0;
  for (const word of words) {
    if (entry.title.includes(word)) total += 10;
    else if (entry.pattern.includes(word)) total += 4;
    else if (entry.text.includes(word)) total += 1;
    else return 0;
  }
  if (entry.title === phrase) total += 100;
  else if (entry.title.startsWith(phrase)) total += 50;
  else if (entry.title.includes(phrase)) total += 25;
  return total;
}

function update(address = true) {
  const phrase = clean(search.value);
  const words = phrase.split(" ").filter(Boolean);
  const scores = new Map();
  for (const entry of entries) {
    const fits =
      (!chosen.type || entry.el.dataset.type === chosen.type) &&
      (!chosen.addon || entry.el.dataset.addon === chosen.addon);
    const points = fits ? score(entry, words, phrase) : 0;
    scores.set(entry, points);
    entry.el.hidden = !points;
  }
  list.append(...entries.toSorted((a, b) => scores.get(b) - scores.get(a) || a.order - b.order).map((e) => e.el));

  const count = [...scores.values()].filter(Boolean).length;
  $("#count").textContent = count === 1 ? "1 entry" : `${count} entries`;
  $("#nothing").hidden = count > 0;
  for (const button of buttons) {
    const { type, addon } = button.dataset;
    button.setAttribute("aria-pressed", String(type ? chosen.type === type : chosen.addon === addon));
  }
  $("#chips").replaceChildren(
    ...Object.keys(chosen)
      .filter((group) => chosen[group])
      .map((group) => {
        const chip = document.createElement("button");
        chip.type = "button";
        chip.textContent = `${chosen[group]} ×`;
        chip.setAttribute("aria-label", `Remove the filter ${chosen[group]}`);
        chip.onclick = () => {
          chosen[group] = "";
          update();
          search.focus();
        };
        return chip;
      }),
  );
  if (address) {
    const query = new URLSearchParams(Object.entries({ q: phrase, ...chosen }).filter(([, value]) => value));
    history.replaceState(null, "", query.size ? `?${query}` : location.pathname);
  }
}

function readAddress() {
  const query = new URLSearchParams(location.search);
  search.value = query.get("q") ?? "";
  for (const group of Object.keys(chosen)) {
    const value = query.get(group) ?? "";
    chosen[group] = buttons.some((b) => b.dataset[group] === value) ? value : "";
  }
}

/** Shows the entry a link points at, whatever was filtered before. */
function openLinked() {
  const entry = entries.find(({ el }) => `#${el.id}` === location.hash)?.el;
  if (!entry) return;
  if (entry.hidden) {
    search.value = chosen.type = chosen.addon = "";
    update(false);
  }
  $("details", entry).open = true;
  entry.scrollIntoView();
}

for (const button of buttons) {
  button.onclick = () => {
    const [group, value] = Object.entries(button.dataset)[0];
    chosen[group] = chosen[group] === value ? "" : value;
    update();
    scrollTo({ top: 0 });
  };
}
search.oninput = () => {
  update();
  if (scrollY > list.offsetTop) scrollTo({ top: 0, behavior: "instant" });
};
addEventListener("keydown", (event) => {
  if (event.key !== "/" || event.ctrlKey || event.metaKey || event.target.matches("input")) return;
  event.preventDefault();
  search.focus();
});

function choose(tab) {
  for (const other of $$("[role=tab]", tab.parentElement)) {
    const on = other === tab;
    other.setAttribute("aria-selected", String(on));
    other.tabIndex = on ? 0 : -1;
    document.getElementById(other.getAttribute("aria-controls")).hidden = !on;
  }
}
for (const tab of $$("[role=tab][aria-selected=true]")) choose(tab);
list.addEventListener("click", async (event) => {
  const tab = event.target.closest("[role=tab]");
  if (tab) choose(tab);
  const copy = event.target.closest(".copy");
  if (copy) {
    try {
      await navigator.clipboard.writeText($("pre", copy.parentElement).textContent);
      copy.textContent = "Copied";
    } catch {
      copy.textContent = "Couldn't copy";
    }
    setTimeout(() => (copy.textContent = "Copy"), 1500);
  }
});
list.addEventListener("keydown", (event) => {
  const tab = event.target.closest("[role=tab]");
  const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
  if (!tab || !step) return;
  const tabs = $$("[role=tab]", tab.parentElement);
  const next = tabs[(tabs.indexOf(tab) + step + tabs.length) % tabs.length];
  choose(next);
  next.focus();
});

readAddress();
update(false);
openLinked();
addEventListener("hashchange", openLinked);
