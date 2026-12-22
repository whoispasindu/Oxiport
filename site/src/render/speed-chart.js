import { html } from "./html.js";
import { bestResult, formatMs, formatSpeedup, median } from "./parts.js";

const LOWEST = 0.4;
const HIGHEST = 6000;
const TICKS = [1, 10, 100, 1000];
const NOTICEABLE = 1.5;

/** Where a speedup is on the chart's logarithmic axis, in percent. */
export const position = (speedup) => ((Math.log(speedup / LOWEST) / Math.log(HIGHEST / LOWEST)) * 100).toFixed(2);

const grid = html`<span class="slower-zone" style="width:${position(1)}%"></span>
  ${TICKS.map((tick) => html`<span class="tick" style="left:${position(tick)}%"></span>`)}`;

const mark = ({ name, original_ms, port_ms, speedup }) => html`<span
  class="nut ${speedup < NOTICEABLE ? "nut-level" : ""}"
  style="left:${position(speedup)}%"
  data-name="${name}"
  data-times="${formatMs(original_ms)} → ${formatMs(port_ms)}"
  data-speedup="${formatSpeedup(speedup)}"
></span>`;

const row = (tool) => {
  const speedups = tool.bench.results.map((result) => result.speedup);
  return html`<li class="speed-row">
    <a class="speed-name" href="/tools/${tool.id}/">${tool.replaces}</a>
    <div class="speed-track" data-track aria-hidden="true">${grid} ${tool.bench.results.map(mark)}</div>
    <p class="speed-value">
      <span class="sr-only">${speedups.length} measurements. Typical: </span>${formatSpeedup(median(speedups))}
    </p>
    <p class="speed-value speed-best"><span class="sr-only">Best: </span>${formatSpeedup(Math.max(...speedups))}</p>
  </li>`;
};

/** One row per tool and one mark per measurement, the slow ones included. */
export const speedChart = (built) => html`<div class="speed-chart" data-speed-chart>
  <div class="speed-row speed-head" aria-hidden="true">
    <span></span>
    <div class="speed-axis">
      <span class="speed-slower">slower</span>
      ${TICKS.map((tick) => html`<span style="left:${position(tick)}%">${formatSpeedup(tick)}</span>`)}
    </div>
    <span class="speed-value">Typical</span>
    <span class="speed-value">Best</span>
  </div>
  <ul>
    ${built.toSorted((a, b) => bestResult(b.bench).speedup - bestResult(a.bench).speedup).map(row)}
  </ul>
  <div class="speed-tip" data-tip hidden><strong></strong><span></span><em></em></div>
</div>`;
