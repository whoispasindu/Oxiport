import { html } from "./html.js";
import { REPO, page } from "./layout.js";
import {
  bars,
  bestResult,
  copyLine,
  formatCount,
  formatSpeedup,
  installCommand,
  installNote,
  median,
  session,
  swap,
  testedOn,
} from "./parts.js";
import { history } from "./updates.js";

const result = (entry, original) => html`<li
  class="grid gap-x-8 gap-y-3 border-t border-edge py-5 md:grid-cols-[1fr_2fr_7rem]"
>
  <h3 class="font-semibold">${entry.name}</h3>
  <div class="grid content-start gap-1.5">${bars(entry, original)}</div>
  <p class="font-mono text-lg font-bold md:text-right ${entry.speedup >= 1.5 ? "text-hot" : "text-muted"}">
    ${entry.speedup === 1 ? "Same speed" : formatSpeedup(entry.speedup)}
  </p>
</li>`;

const fact = (value, label) => html`<div>
  <dt class="text-sm text-muted">${label}</dt>
  <dd class="font-mono text-2xl font-extrabold tracking-tight">${value}</dd>
</div>`;

const facts = (tool, best) => html`<dl class="mt-8 flex flex-wrap gap-x-10 gap-y-4">
  ${fact(formatSpeedup(median(tool.bench.results.map((entry) => entry.speedup))), "Typical speedup")}
  ${fact(formatSpeedup(best.speedup), "Best speedup")}
  ${fact(formatCount(tool.upstreamTests.passed), "Original tests passed")}
</dl>`;

const NEIGHBOURS = 6;

/** The tools that follow this one in the list, so that every page is linked from some others. */
const neighbours = (tool, built) => {
  const at = built.findIndex(({ id }) => id === tool.id);
  return [...built.slice(at + 1), ...built.slice(0, at)].slice(0, NEIGHBOURS);
};

const others = (tool, built) => html`<section class="band">
  <div class="wrap py-16">
    <h2 class="title">More tools</h2>
    <ul class="mt-6 grid gap-x-12 sm:grid-cols-2 lg:grid-cols-3">
      ${neighbours(tool, built).map(
        (other) => html`<li>
          <a class="more-tool" href="/tools/${other.id}/"
            >${other.replaces}<span>up to ${formatSpeedup(bestResult(other.bench).speedup)}</span></a
          >
        </li>`,
      )}
    </ul>
    <p class="mt-6"><a class="link" href="/#directory">See all ${built.length} libraries</a></p>
  </div>
</section>`;

export const toolPage = (tool, built = []) => {
  const best = bestResult(tool.bench);
  const { passed, total } = tool.upstreamTests;
  return page({
    path: `/tools/${tool.id}/`,
    title: `${tool.package}: a faster ${tool.replaces}`,
    description: `${tool.does}, up to ${formatSpeedup(best.speedup)} faster than ${tool.replaces}. Passes ${passed} of ${total} of its tests.`,
    main: html`<section class="band gears">
        <div class="wrap grid items-center gap-x-14 gap-y-10 py-14 lg:grid-cols-2 lg:py-20">
          <div>
            <p class="font-mono text-sm text-hot">Replaces ${tool.replaces} ${tool.originalVersion}</p>
            <h1 class="title mt-2 [overflow-wrap:anywhere]">${tool.package}</h1>
            <p class="lead mt-4">${tool.does}, up to ${formatSpeedup(best.speedup)} faster.</p>
            ${facts(tool, best)}
            <div class="mt-8 max-w-xl">${copyLine(installCommand(tool))}</div>
            <p class="mt-3 text-sm text-muted">${installNote(tool)}</p>
            <p class="mt-6 flex flex-wrap gap-x-6 gap-y-2">
              <a class="link" href="${REPO}/tree/main/packages/${tool.id}">Source</a>
              ${tool.published && html`<a class="link" href="https://pypi.org/project/${tool.package}/">PyPI</a>`}
              <a class="link" href="${tool.original}">Original library</a>
              ${tool.published && html`<a class="link" href="#history">Version history</a>`}
            </p>
          </div>
          <div class="code-box">
            <h2 class="label">Change one line</h2>
            ${swap(tool.swap)}
            <h2 class="label mt-6">Get the same result</h2>
            ${session(tool)}
          </div>
        </div>
      </section>
      <section class="band bg-panel">
        <div class="wrap py-16">
          <h2 class="title">Every measurement, slow ones included</h2>
          <p class="mt-4 max-w-prose">${tool.pitch}</p>
          <p class="mt-3 text-muted">Each pair of bars has its own scale. Shorter is faster.</p>
          <ul class="mt-8">
            ${tool.bench.results.map((entry) => result(entry, tool.replaces))}
          </ul>
          <p class="max-w-3xl border-t border-edge pt-6 text-sm text-muted">${tool.bench.note} ${testedOn(tool.bench)}</p>
        </div>
      </section>
      <section class="band">
        <div class="wrap grid gap-x-14 gap-y-6 py-16 lg:grid-cols-[21rem_1fr]">
          <h2 class="title">Known differences</h2>
          <div>
            <p class="text-lg font-semibold text-patina">
              ${formatCount(passed)} of ${formatCount(total)} of the original's own tests pass, unedited.
            </p>
            <ul class="mt-5 grid max-w-prose list-disc gap-3 pl-5">
              ${tool.differences.map((difference) => html`<li>${difference}</li>`)}
            </ul>
            <p class="mt-6">
              <a class="link" href="${REPO}/blob/main/packages/${tool.id}/COMPAT.md">Read the full notes</a>
            </p>
            <p class="mt-10 max-w-prose border-t border-edge pt-5 text-sm text-muted">
              ${tool.credit} ${tool.license} license, the same as the original.
            </p>
          </div>
        </div>
      </section>
      ${history(tool)} ${built.length > 1 && others(tool, built)}`,
  });
};
