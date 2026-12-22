const toggle = document.querySelector("[data-theme-toggle]");
const deviceLight = matchMedia("(prefers-color-scheme: light)");
const root = document.documentElement;

const showNextTheme = () => {
  const theme = root.dataset.theme ?? (deviceLight.matches ? "light" : "dark");
  const next = theme === "light" ? "dark" : "light";
  toggle.dataset.next = next;
  toggle.ariaLabel = toggle.title = `Switch to ${next} mode`;
};

toggle.addEventListener("click", () => {
  root.dataset.theme = toggle.dataset.next;
  showNextTheme();
  try {
    localStorage.setItem("theme", root.dataset.theme);
  } catch {}
});
deviceLight.addEventListener("change", showNextTheme);
showNextTheme();
toggle.hidden = false;
