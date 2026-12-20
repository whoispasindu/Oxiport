import { html } from "./html.js";
import { REPO, page } from "./layout.js";
import { bars, bestResult, copyLine, installCommand, installNote, speedup, swap, terminal, testedOn } from "./parts.js";

const result = (entry, original) => html`<li
  class="grid gap-x-8 gap-y-3 border-t border-edge py-6 md:grid-cols-[1fr_2fr_8rem]"
>
  <h3 class="font-bold">${entry.name}</h3>
  <div class="grid content-start gap-2">${bars(entry, original)}</div>
  <p class="font-mono text-lg font-bold md:text-right ${entry.speedup >= 1.5 ? "text-hot" : "text-muted"}">
    ${speedup(entry.speedup)}
  </p>
</li>`;

const session = (tool) => html`<pre class="code mt-5"><code>${tool.example.map(
  (line) => html`<span class="text-muted">&gt;&gt;&gt;</span> ${line}
`,
)}<span class="text-patina">${tool.output}</span></code></pre>`;

export const toolPage = (tool) => {
  const best = bestResult(tool.bench);
  const { passed, total } = tool.upstreamTests;
  return page({
    path: `/tools/${tool.id}/`,
    title: `${tool.package}: a faster ${tool.replaces}`,
    description: `${tool.does}, up to ${best.speedup}x faster than ${tool.replaces}. Passes ${passed} of ${total} of its tests.`,
    main: html`<section class="band metal">
        <div class="wrap grid items-center gap-x-14 gap-y-10 py-16 lg:grid-cols-2 lg:py-20">
          <div>
            <p class="font-mono text-sm text-hot">Replaces ${tool.replaces} ${tool.originalVersion}</p>
            <h1 class="heading mt-2">${tool.package}</h1>
            <p class="lead mt-4">${tool.does}, up to ${best.speedup}x faster.</p>
            <div class="mt-7 max-w-xl">${copyLine(installCommand(tool))}</div>
            <p class="mt-3 text-sm text-muted">${installNote(tool)}</p>
            <div class="mt-6 flex flex-wrap gap-3">
              <a class="button-line" href="${REPO}/tree/main/packages/${tool.id}">Source</a>
              ${tool.published && html`<a class="button-line" href="https://pypi.org/project/${tool.package}/">PyPI</a>`}
              <a class="button-line" href="${tool.original}">Original library</a>
            </div>
          </div>
          ${terminal("Change one line", html`${swap(tool.swap)} ${session(tool)}`)}
        </div>
      </section>
      <section class="band">
        <div class="wrap py-16">
          <h2 class="title">Every measurement, slow ones included</h2>
          <p class="lead mt-4">Each pair of bars has its own scale. Shorter is faster.</p>
          <ul class="mt-8">
            ${tool.bench.results.map((entry) => result(entry, tool.replaces))}
          </ul>
          <p class="max-w-3xl border-t border-edge pt-6 text-sm text-muted">${tool.bench.note} ${testedOn(tool.bench)}</p>
        </div>
      </section>
      <section class="band bg-panel">
        <div class="wrap grid gap-x-14 gap-y-8 py-16 lg:grid-cols-[1fr_2fr]">
          <div>
            <p class="figure text-patina">${passed}/${total}</p>
            <p class="mt-3 max-w-64">of the original's own tests pass, unedited</p>
          </div>
          <div>
            <h2 class="title">Known differences</h2>
            <ul class="mt-5 grid max-w-prose list-disc gap-3 pl-5">
              ${tool.differences.map((difference) => html`<li>${difference}</li>`)}
            </ul>
            <p class="mt-6">
              <a class="link" href="${REPO}/blob/main/packages/${tool.id}/COMPAT.md">Read the full notes</a>
            </p>
          </div>
        </div>
      </section>
      <section class="band">
        <div class="wrap py-12">
          <p class="max-w-prose">${tool.credit} ${tool.license} license, the same as the original.</p>
        </div>
      </section>`,
  });
};
