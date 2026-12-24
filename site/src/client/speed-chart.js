import { foldable } from "./more.js";

const REACH_PX = 24;

const chart = document.querySelector("[data-speed-chart]");

const nearest = (track, x) => {
  let found = null;
  let distance = REACH_PX;
  for (const nut of track.querySelectorAll(".nut")) {
    const { left, width } = nut.getBoundingClientRect();
    const gap = Math.abs(left + width / 2 - x);
    if (gap < distance) [found, distance] = [nut, gap];
  }
  return found;
};

/** Shows the measurement under the pointer or finger. */
const start = () => {
  const tip = chart.querySelector("[data-tip]");
  const [speedup, name, times] = tip.children;
  let shown = null;
  foldable(chart.querySelector("[data-more]"))([...chart.querySelectorAll("li")]);

  const show = (nut) => {
    if (nut === shown) return;
    shown?.removeAttribute("data-on");
    shown = nut;
    tip.hidden = !nut;
    if (!nut) return;
    nut.dataset.on = "";
    speedup.textContent = nut.dataset.speedup;
    name.textContent = nut.dataset.name;
    times.textContent = nut.dataset.times;
    const area = chart.getBoundingClientRect();
    const box = nut.getBoundingClientRect();
    const half = tip.offsetWidth / 2;
    const center = box.left + box.width / 2 - area.left;
    tip.style.left = `${Math.min(Math.max(center, half), area.width - half)}px`;
    tip.style.top = `${box.top - area.top}px`;
  };

  const point = (event) => {
    const track = event.target.closest("[data-track]");
    show(track && nearest(track, event.clientX));
  };
  chart.addEventListener("pointermove", point);
  chart.addEventListener("pointerdown", point);
  chart.addEventListener("pointerleave", (event) => {
    if (event.pointerType === "mouse") show(null);
  });
};

if (chart) start();
