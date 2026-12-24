import { foldable } from "./more.js";
import { normalize, parseRequirements } from "./requirements.js";

const finder = document.querySelector("[data-finder]");

const summary = (shown, total, wanted) => {
  if (!wanted || wanted.length < 2) return `${shown.length} of ${total} ports`;
  const covered = wanted.filter((name) => shown.some((port) => port.kind !== "planned" && port.names.includes(name)));
  return `${covered.length} of your ${wanted.length} packages have a Rust port`;
};

/** Filters the list by kind, by a search word, or by a pasted requirements file. */
const start = () => {
  const input = finder.querySelector("textarea");
  const filters = [...finder.querySelectorAll("[data-filter]")];
  const found = finder.querySelector("[data-found]");
  const installAll = finder.querySelector("[data-install-all]");
  const none = document.querySelector("[data-none]");
  const ports = [...document.querySelectorAll("[data-ports] > li")].map((row) => ({
    row,
    kind: row.dataset.kind,
    search: row.dataset.search,
    names: row.dataset.names.split("|").map(normalize),
    package: row.querySelector("[data-package]")?.dataset.package,
  }));
  const fold = foldable(document.querySelector("#directory [data-more]"));
  let kind = "ours";

  const update = () => {
    const text = input.value.trim();
    const wanted = text ? parseRequirements(text) : null;
    const matches = (port) =>
      wanted ? port.names.some((name) => wanted.includes(name)) : port.search.includes(text.toLowerCase());
    const shown = ports.filter((port) => (kind === "all" || port.kind === kind) && matches(port));
    for (const port of ports) port.row.hidden = true;
    fold(shown.map((port) => port.row), !text);
    for (const button of filters) button.ariaPressed = String(button.dataset.filter === kind);

    const packages = shown.map((port) => port.package).filter(Boolean);
    installAll.hidden = !wanted || packages.length < 2;
    installAll.dataset.copy = `pip install ${packages.join(" ")}`;
    found.textContent = summary(shown, ports.length, wanted);
    none.hidden = shown.length > 0;
  };

  input.addEventListener("input", () => {
    kind = input.value.trim() ? "all" : "ours";
    update();
  });
  finder.addEventListener("click", (event) => {
    const button = event.target.closest("[data-filter]");
    if (!button) return;
    kind = button.dataset.filter;
    update();
  });
  finder.hidden = false;
  update();
};

if (finder) start();
