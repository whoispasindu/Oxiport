import { html } from "./html.js";
import { REPO } from "./layout.js";

const number = new Intl.NumberFormat("en", { maximumSignificantDigits: 3 });
const count = new Intl.NumberFormat("en");

export const formatMs = (ms) => `${number.format(ms)} ms`;

export const formatCount = (value) => count.format(value);

export const formatSpeedup = (value) => `${count.format(value)}x`;

export const formatDate = (iso) =>
  new Intl.DateTimeFormat("en", { dateStyle: "medium", timeZone: "UTC" }).format(new Date(iso));

export const installCommand = (tool) =>
  tool.published
    ? `pip install ${tool.package}`
    : `pip install "git+${REPO}#subdirectory=packages/${tool.id}"`;

export const installNote = (tool) =>
  tool.published
    ? "Prebuilt for Linux, macOS and Windows. You do not need Rust."
    : "Not on PyPI yet. For now this builds from source, so you need Rust installed.";

/** A command with a copy button. The package name lets the page join several commands into one. */
export const copyLine = (command, packageName) => html`<div class="copy-line">
  <code>${command}</code>
  <button type="button" class="copy" data-copy="${command}" ${packageName && html`data-package="${packageName}"`}>
    Copy
  </button>
</div>`;

export const bestResult = (bench) =>
  bench.results.reduce((best, result) => (result.speedup > best.speedup ? result : best));

/** The best known libraries first. */
export const byDownloads = (built) => built.toSorted((a, b) => (b.downloads ?? 0) - (a.downloads ?? 0));

export const median = (values) => {
  const sorted = values.toSorted((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  const value = sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
  return Number(value.toPrecision(2));
};

const bar = (kind, label, ms, share, raceMs) => html`<div class="bar-row">
  <span class="bar-label">${label}</span>
  <span class="bar-track"
    ><span
      class="bar bar-${kind}"
      style="width:${(share * 100).toFixed(2)}%"
      ${raceMs && html`data-race-ms="${(share * raceMs).toFixed(1)}"`}
    ></span
  ></span>
  <span class="bar-value">${formatMs(ms)}</span>
</div>`;

/** Two bars on one scale: the original library and the port. With a race time, the page can animate them. */
export const bars = ({ original_ms, port_ms }, original, raceMs) => {
  const slowest = Math.max(original_ms, port_ms);
  return html`${bar("original", original, original_ms, original_ms / slowest, raceMs)}
  ${bar("port", "Oxiport", port_ms, port_ms / slowest, raceMs)}`;
};

export const swap = ({ before, after }) => html`<pre class="diff"><code><span class="diff-old">- ${before}</span>
<span class="diff-new">+ ${after}</span></code></pre>`;

/** The tool's example as a Python session. */
export const session = (tool) => html`<pre class="code"><code>${tool.example.map(
  (line) => html`<span class="text-muted">&gt;&gt;&gt;</span> ${line}
`,
)}<span class="text-patina">${tool.output}</span></code></pre>`;

export const testedOn = (bench) =>
  `Measured on ${bench.machine}, ${bench.python}, against ${bench.original}, on ${formatDate(bench.date)}.`;
