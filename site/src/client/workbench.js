const bench = document.querySelector("[data-bench]");
const still = matchMedia("(prefers-reduced-motion: reduce)");

const race = (panel) => {
  if (still.matches) return;
  for (const bar of panel.querySelectorAll("[data-race-ms]")) {
    bar.animate([{ width: "0%" }, { width: bar.style.width }], Number(bar.dataset.raceMs));
  }
};

/** Turns the links to the tool pages into tabs that swap the panel in place. */
const start = () => {
  const list = bench.querySelector("[data-options]");
  const tabs = [...list.children];
  const panelOf = (tab) => document.getElementById(tab.dataset.pick);

  const pick = (chosen) => {
    for (const tab of tabs) {
      const selected = tab === chosen;
      tab.ariaSelected = String(selected);
      tab.tabIndex = selected ? 0 : -1;
      panelOf(tab).toggleAttribute("data-off", !selected);
    }
    race(panelOf(chosen));
  };

  list.setAttribute("role", "tablist");
  list.setAttribute("aria-labelledby", "bench-caption");
  for (const tab of tabs) {
    const panel = panelOf(tab);
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-controls", panel.id);
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", tab.id);
    panel.querySelector("[data-race-controls]").hidden = still.matches;
  }

  list.addEventListener("click", (event) => {
    const tab = event.target.closest("[role=tab]");
    if (!tab || event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    pick(tab);
  });
  list.addEventListener("keydown", (event) => {
    const at = tabs.indexOf(document.activeElement);
    const next = {
      ArrowDown: at + 1,
      ArrowRight: at + 1,
      ArrowUp: at - 1,
      ArrowLeft: at - 1,
      Home: 0,
      End: tabs.length - 1,
      " ": at,
    }[event.key];
    if (at < 0 || next === undefined) return;
    event.preventDefault();
    const tab = tabs.at(next % tabs.length);
    pick(tab);
    tab.focus();
  });
  bench.addEventListener("click", (event) => {
    if (event.target.closest("[data-race]")) race(event.target.closest("[role=tabpanel]"));
  });
  pick(tabs[0]);
};

if (bench) start();
