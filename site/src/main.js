const COPIED_MS = 1600;

const copy = async (button) => {
  const label = button.textContent;
  button.disabled = true;
  try {
    await navigator.clipboard.writeText(button.dataset.copy);
    button.textContent = "Copied";
  } catch {
    button.textContent = "Copy failed";
  }
  setTimeout(() => {
    button.textContent = label;
    button.disabled = false;
  }, COPIED_MS);
};

document.addEventListener("click", (event) => {
  const button = event.target.closest("[data-copy]");
  if (button) copy(button);
});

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

const search = document.querySelector("#search");
if (search) {
  const tiles = [...document.querySelectorAll("[data-tiles] > li")];
  const count = document.querySelector("[data-count]");
  const empty = document.querySelector("[data-empty]");
  const filter = () => {
    const query = search.value.trim().toLowerCase();
    for (const tile of tiles) tile.hidden = !tile.dataset.search.includes(query);
    const shown = tiles.filter((tile) => !tile.hidden).length;
    count.textContent = `${shown} ${shown === 1 ? "port" : "ports"}`;
    empty.hidden = shown > 0;
  };
  search.addEventListener("input", filter);
  filter();
}

const request = document.querySelector("[data-request]");
request?.addEventListener("submit", () => {
  request.elements.title.value = `Request: ${request.elements.library.value.trim()}`;
});

const race = document.querySelector("[data-race]");
if (race && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
  const replay = race.querySelector("[data-replay]");
  replay.hidden = false;
  replay.addEventListener("click", () => {
    for (const bar of race.querySelectorAll("[data-ms]")) {
      bar.animate([{ width: "0%" }, { width: bar.style.width }], { duration: Number(bar.dataset.ms) });
    }
  });
}
