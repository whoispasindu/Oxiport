import { contribute, faq, request } from "./community.js";
import { directory } from "./directory.js";
import { html } from "./html.js";
import { REPO, page } from "./layout.js";
import { byDownloads, formatCount } from "./parts.js";
import { speedChart } from "./speed-chart.js";
import { workbench } from "./workbench.js";

const hero = (built) => html`<section class="band gears">
  <div class="wrap pt-14 pb-20 lg:pt-20">
    <div class="grid items-end gap-x-14 gap-y-6 lg:grid-cols-[1.25fr_1fr]">
      <h1 class="display">Same Python.<br /><span class="text-hot">Rust speed.</span></h1>
      <div>
        <p class="lead">
          Drop-in replacements for slow Python libraries, with the core rewritten in Rust. Change one import and keep the
          rest of your code.
        </p>
        <div class="mt-6 flex flex-wrap gap-3">
          <a class="button-solid" href="#directory">Find your library</a>
          <a class="button-line" href="${REPO}">View on GitHub</a>
        </div>
      </div>
    </div>
    <div class="mt-12">${workbench(built)}</div>
    <p class="mt-4 text-sm text-muted">
      Python 3.9 and newer on Linux, macOS and Windows. The builds are ready-made, so you do not need Rust.
    </p>
  </div>
</section>`;

const benchmarks = (built) => {
  const results = built.flatMap((tool) => tool.bench.results);
  const slower = results.filter((result) => result.speedup < 1).length;
  return html`<section id="benchmarks" class="band bg-panel">
    <div class="wrap py-20">
      <h2 class="title">Every measurement, slow ones included</h2>
      <p class="lead mt-4">
        Each hexagon is one benchmark against the original library, with the most downloaded libraries first. ${slower}
        of ${results.length} are slower, and we show them too.
      </p>
      <div class="mt-10">${speedChart(built)}</div>
      <p class="mt-6 text-sm text-muted">
        All measured on the same laptop. The scale is logarithmic: each line is ten times faster than the one before. Gray
        ones are less than 1.5 times faster, and those in the shaded part are slower. Pick a library for the exact times.
        Typical is the median.
      </p>
    </div>
  </section>`;
};

const PROOF = [
  ["Checked side by side", "Both versions get the same random input and have to give the same result."],
  ["Nothing left out", "Features we have not ported run the original Python code, which comes with the package."],
  ["Differences in the open", "The few known ones are listed on each tool's page, before you install anything."],
];

const proof = (built) => {
  const passed = built.reduce((sum, tool) => sum + tool.upstreamTests.passed, 0);
  return html`<section class="rust-band gears">
    <div class="wrap grid gap-x-16 gap-y-10 py-16 lg:grid-cols-[1fr_1.5fr] lg:py-20">
      <div>
        <h2 class="figure">${formatCount(passed)}</h2>
        <p class="mt-4 max-w-72 text-lg">of the original libraries' own tests pass on our versions, unedited.</p>
      </div>
      <dl class="grid gap-x-10 gap-y-7 sm:grid-cols-3">
        ${PROOF.map(
          ([title, text]) => html`<div class="border-t border-white/35 pt-4">
            <dt class="font-bold">${title}</dt>
            <dd class="mt-2">${text}</dd>
          </div>`,
        )}
      </dl>
    </div>
  </section>`;
};

export const homePage = (data, tools) => {
  const built = byDownloads(tools);
  return page({
    path: "/",
    title: "Oxiport: Rust speed for slow Python libraries",
    description:
      "Drop-in replacements for slow Python libraries, rewritten in Rust. Change one import, see measured benchmarks, and request the next tool.",
    main: html`${hero(built)} ${benchmarks(built)} ${proof(built)} ${directory(data, built)} ${request} ${contribute}
    ${faq}`,
  });
};
