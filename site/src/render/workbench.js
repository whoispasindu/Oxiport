import { html } from "./html.js";
import { bars, bestResult, copyLine, formatSpeedup, installCommand, session, swap } from "./parts.js";

const RACE_MS = 1400;
const SHOWN = 8;

const rough = new Intl.NumberFormat("en", { maximumSignificantDigits: 2 });

/** Says how much slower or faster than in reality the race is shown. */
export const raceNote = (ms) => {
  const factor = RACE_MS / ms;
  if (factor > 1.5) return `Slowed down ${rough.format(factor)} times so you can see it`;
  if (factor < 0.67) return `Sped up ${rough.format(1 / factor)} times`;
  return "Shown in real time";
};

const option = (tool) => html`<a
  class="bench-option"
  id="pick-${tool.id}"
  href="/tools/${tool.id}/"
  data-pick="bench-${tool.id}"
  >${tool.replaces}<span>${formatSpeedup(bestResult(tool.bench).speedup)}</span></a
>`;

const panel = (tool, index) => {
  const best = bestResult(tool.bench);
  return html`<div class="bench-panel" id="bench-${tool.id}" ${index > 0 && html`data-off`}>
    <div>
      <h2 class="text-xl font-bold tracking-tight">${tool.does}</h2>
      <p class="mt-2 text-muted">${tool.pitch}</p>
      <h3 class="label mt-7">Change one line</h3>
      ${swap(tool.swap)}
      <h3 class="label mt-6">Get the same result</h3>
      ${session(tool)}
    </div>
    <div class="flex flex-col">
      <h3 class="label">${best.name}</h3>
      <div class="grid gap-3">${bars(best, tool.replaces, RACE_MS)}</div>
      <p class="mt-6 flex flex-wrap items-baseline gap-x-3">
        <strong class="font-mono text-5xl font-extrabold tracking-tight text-hot">${formatSpeedup(best.speedup)}</strong>
        <span class="text-lg font-semibold">faster at its best</span>
      </p>
      <p class="mt-2 min-h-6 text-sm text-muted">
        <span data-race-controls hidden
          >${raceNote(best.original_ms)}. <button type="button" class="link" data-race>Race again</button></span
        >
      </p>
      <div class="mt-auto pt-6">
        ${copyLine(installCommand(tool))}
        <p class="mt-3 text-sm">
          <a class="link" href="/tools/${tool.id}/">See all ${tool.bench.results.length} measurements</a>
        </p>
      </div>
    </div>
  </div>`;
};

/** The first tools in one box: pick a library, see the change, a real result and a race. */
export const workbench = (built) => html`<div class="bench" id="tools" data-bench>
  <div class="bench-side">
    <p class="bench-caption" id="bench-caption">Pick a library</p>
    <div class="bench-options" data-options>${built.slice(0, SHOWN).map(option)}</div>
    <a class="bench-all" href="#directory">See all ${built.length}</a>
  </div>
  <div class="bench-panels">${built.slice(0, SHOWN).map(panel)}</div>
</div>`;
