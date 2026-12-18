import { html } from "./html.js";
import { REPO } from "./layout.js";

const number = new Intl.NumberFormat("en", { maximumSignificantDigits: 3 });

export const formatMs = (ms) => `${number.format(ms)} ms`;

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

export const copyLine = (command) => html`<div class="copy-line">
  <code>${command}</code>
  <button type="button" class="copy" data-copy="${command}">Copy</button>
</div>`;

export const bestResult = (bench) =>
  bench.results.reduce((best, result) => (result.speedup > best.speedup ? result : best));

const bar = (kind, label, ms, width, ending) => html`<div class="bar-row">
  <span class="bar-label">${label}</span>
  <span class="bar-track"><span class="bar bar-${kind}" style="width:${width}%" data-ms="${ms}"></span></span>
  <span class="bar-value">${ending}</span>
</div>`;

/** Two bars on one scale: the original library and the port. */
export const bars = (result, original) => {
  const slowest = Math.max(result.original_ms, result.port_ms);
  const width = (ms) => ((ms / slowest) * 100).toFixed(2);
  return html`${bar("original", original, result.original_ms, width(result.original_ms), formatMs(result.original_ms))}
  ${bar("port", "Oxiport", result.port_ms, width(result.port_ms), formatMs(result.port_ms))}`;
};

export const speedup = (value) => (value === 1 ? "Same speed" : `${value}x`);

export const terminal = (title, content) => html`<div class="terminal">
  <div class="terminal-title">${title}</div>
  <div class="p-5 sm:p-6">${content}</div>
</div>`;

export const swap = ({ before, after }) => html`<pre class="diff"><code><span class="diff-old">- ${before}</span>
<span class="diff-new">+ ${after}</span></code></pre>`;

export const testedOn = (bench) =>
  `Measured on ${bench.machine}, ${bench.python}, against ${bench.original}, on ${formatDate(bench.date)}.`;
