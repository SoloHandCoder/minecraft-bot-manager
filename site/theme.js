// Light or dark, chosen before the page shows. The button works on every page.
{
  const root = document.documentElement;
  const set = (dark) => {
    root.dataset.theme = dark ? "dark" : "light";
    const button = document.querySelector("#theme");
    if (button) button.textContent = dark ? "Light mode" : "Dark mode";
  };
  let saved = null;
  try {
    saved = localStorage.getItem("theme");
  } catch {}
  set(saved ? saved === "dark" : matchMedia("(prefers-color-scheme: dark)").matches);
  addEventListener("DOMContentLoaded", () => {
    const button = document.querySelector("#theme");
    button.hidden = false;
    set(root.dataset.theme === "dark");
    button.onclick = () => {
      const dark = root.dataset.theme !== "dark";
      set(dark);
      try {
        localStorage.setItem("theme", dark ? "dark" : "light");
      } catch {}
    };
  });
}
