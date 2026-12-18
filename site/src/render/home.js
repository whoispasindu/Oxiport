import { html } from "./html.js";
import { REPO, page } from "./layout.js";
import {
  bars,
  bestResult,
  copyLine,
  formatDate,
  formatMs,
  installCommand,
  installNote,
  swap,
  terminal,
  testedOn,
} from "./parts.js";

const REQUESTS = `${REPO}/issues?q=is%3Aissue+is%3Aopen+label%3Aenhancement+sort%3Areactions-%2B1-desc`;

const STATUS = { built: "Built", building: "Building now", planned: "Planned" };

const plural = (count, word) => `${count} ${word}${count === 1 ? "" : "s"}`;

const hero = (tool, builtCount) => {
  const best = bestResult(tool.bench);
  return html`<section class="band metal">
    <div class="wrap grid items-center gap-x-14 gap-y-12 py-16 lg:grid-cols-[1fr_1.05fr] lg:py-24">
      <div>
        <h1 class="display">Same Python.<br />Rust speed.</h1>
        <p class="lead mt-6">
          Drop-in replacements for slow Python libraries, with the core rewritten in Rust. Change one import and keep the
          rest of your code.
        </p>
        <div class="mt-8 flex flex-wrap gap-3">
          <button type="button" class="button-solid" data-copy="${installCommand(tool)}">Copy install command</button>
          <a class="button-line" href="${REPO}">View on GitHub</a>
        </div>
        <p class="mt-4 max-w-md text-sm text-muted">${installNote(tool)}</p>
        <ul class="specs mt-8">
          <li>${plural(builtCount, "tool")} built</li>
          <li>Python 3.9+</li>
          <li>Linux, macOS, Windows</li>
        </ul>
      </div>
      <div data-race>
        ${terminal(
          "python",
          html`<pre class="code"><code><span class="text-muted">&gt;&gt;&gt;</span> ${tool.example.at(-1)}
<span class="text-patina">${tool.output}</span></code></pre>
            <div class="mt-7 grid gap-4">${bars(best, tool.replaces)}</div>
            <div class="mt-7 flex flex-wrap items-center justify-between gap-4">
              <p class="font-mono text-3xl font-bold text-hot">${best.speedup}x faster</p>
              <button type="button" class="button-line !min-h-11 !px-4 text-sm" data-replay hidden>Replay in real time</button>
            </div>`,
        )}
      </div>
    </div>
  </section>`;
};

const ticker = ({ ours, community }) => {
  const names = [...new Set([...ours.map((tool) => tool.replaces), ...community.flatMap((port) => port.replaces)])];
  const strip = names.map((name) => html`<span>${name}</span><span class="text-rust">◆</span>`);
  return html`<div class="ticker" aria-hidden="true"><div class="ticker-strip">${strip}${strip}</div></div>`;
};

const toolBlock = (tool, index) => {
  const best = bestResult(tool.bench);
  return html`<div class="grid items-center gap-x-14 gap-y-8 lg:grid-cols-2">
    <div class="${index % 2 ? "lg:order-last" : ""}">
      <p class="font-mono text-sm text-hot">Replaces ${tool.replaces}</p>
      <h3 class="heading mt-2">${tool.does}</h3>
      <p class="mt-4 max-w-prose">${tool.pitch}</p>
      <p class="mt-4 text-patina">
        ${tool.upstreamTests.passed} of ${tool.upstreamTests.total} of the original's own tests pass.
      </p>
      <p class="mt-7"><a class="button-line" href="/tools/${tool.id}/">See the full results</a></p>
    </div>
    ${terminal(
      "Change one line",
      html`${swap(tool.swap)}
        <p class="mt-5 font-mono text-sm">
          <span class="text-muted">${formatMs(best.original_ms)}</span> before,
          <span class="font-bold text-hot">${formatMs(best.port_ms)}</span> after
        </p>`,
    )}
  </div>`;
};

const tools = (built) => html`<section id="tools" class="band">
  <div class="wrap py-20">
    <h2 class="title">Ready to try</h2>
    <div class="mt-10 grid gap-20">${built.map(toolBlock)}</div>
  </div>
</section>`;

const figure = (value, caption) => html`<div>
  <p class="figure">${value}</p>
  <p class="mt-3 max-w-60">${caption}</p>
</div>`;

const benchmarks = (tool) => {
  const { results } = tool.bench;
  const [first, second] = results.toSorted((a, b) => b.speedup - a.speedup);
  const { passed, total } = tool.upstreamTests;
  const level = results.filter((result) => result.speedup < 1.5).length;
  return html`<section id="benchmarks" class="rust-band">
    <div class="wrap py-20">
      <h2 class="title">Fast where it was slow</h2>
      <div class="mt-10 grid gap-x-10 gap-y-12 sm:grid-cols-2 lg:grid-cols-4">
        ${[first, second].map((result) => figure(`${result.speedup}x`, `faster to ${result.name.toLowerCase()}`))}
        ${figure(`${passed}/${total}`, "of the original's own tests pass")}
        ${figure(`${level}/${results.length}`, "measurements are less than 1.5x faster. We list those too.")}
      </div>
      <p class="mt-12 max-w-3xl text-sm">${tool.replaces} replacement. ${testedOn(tool.bench)}</p>
    </div>
  </section>`;
};

const progressItem = (tool) => html`<li class="progress-item" data-status="${tool.status}">
  <a class="font-mono font-bold" href="${tool.status === "built" ? `/tools/${tool.id}/` : tool.original}"
    >${tool.replaces}</a
  >
  <span class="text-muted">${tool.does}</span>
  <span class="status">${STATUS[tool.status]}</span>
</li>`;

const progress = ({ ours }) => {
  const order = Object.keys(STATUS);
  const sorted = ours.toSorted((a, b) => order.indexOf(a.status) - order.indexOf(b.status));
  const built = ours.filter((tool) => tool.status === "built").length;
  return html`<section id="progress" class="band">
    <div class="wrap py-20">
      <h2 class="title">${built} built, ${ours.length - built} to go</h2>
      <p class="lead mt-4">A tool counts as built once it passes the original's tests and has a measured benchmark.</p>
      <div class="segments mt-8" aria-hidden="true">
        ${sorted.map((tool) => html`<span data-status="${tool.status}"></span>`)}
      </div>
      <ul class="mt-8 grid gap-x-12 lg:grid-cols-2">
        ${sorted.map(progressItem)}
      </ul>
    </div>
  </section>`;
};

const request = html`<section id="request" class="band bg-panel">
  <div class="wrap grid gap-x-16 gap-y-10 py-20 lg:grid-cols-2">
    <div>
      <h2 class="title">Which library slows you down?</h2>
      <p class="lead mt-4">Tell us what to rewrite next. Requests with the most 👍 help decide the order.</p>
      <p class="mt-8"><a class="button-line" href="${REQUESTS}">See and vote on requests</a></p>
    </div>
    <form class="grid gap-5" action="${REPO}/issues/new" method="get" target="_blank" data-request>
      <input type="hidden" name="template" value="request-tool.yml" />
      <input type="hidden" name="title" value="Request: " />
      <label class="field" for="request-library">
        Python library
        <input id="request-library" name="library" required maxlength="100" autocomplete="off" placeholder="e.g. icalendar" />
      </label>
      <label class="field" for="request-reason">
        What is slow?
        <textarea
          id="request-reason"
          name="reason"
          rows="4"
          required
          maxlength="1500"
          placeholder="The functions you call, how much data, and how long it takes"
        ></textarea>
      </label>
      <div class="flex flex-wrap items-center gap-x-5 gap-y-3">
        <button class="button-solid">Continue on GitHub</button>
        <p class="max-w-72 text-sm text-muted">
          Opens a filled-in public issue for you to review. You need a GitHub account.
        </p>
      </div>
    </form>
  </div>
</section>`;

const tile = ({ search, href, name, badge, replaces, install, note, warning, meta }) => html`<li
  class="tile"
  data-search="${search.toLowerCase()}"
>
  <div class="flex items-start justify-between gap-3">
    <a class="font-mono text-lg font-bold" href="${href}">${name}</a>
    <span class="badge badge-${badge.toLowerCase()}">${badge}</span>
  </div>
  <p class="text-muted">Replaces ${replaces}</p>
  ${warning && html`<p class="warning"><strong>Careful:</strong> ${warning}</p>`}
  ${note && html`<p class="text-sm">${note}</p>`}
  <div class="mt-auto grid gap-3 pt-2">
    <p class="text-sm">${meta}</p>
    ${copyLine(install)}
  </div>
</li>`;

const ourTile = (tool) =>
  tile({
    search: `${tool.package} ${tool.replaces} ${tool.does}`,
    href: `/tools/${tool.id}/`,
    name: tool.package,
    badge: "Ours",
    replaces: tool.replaces,
    install: installCommand(tool),
    note: !tool.published && installNote(tool),
    meta: html`<span class="font-bold text-hot">Up to ${bestResult(tool.bench).speedup}x</span> ·
      <span class="text-patina">${tool.upstreamTests.passed}/${tool.upstreamTests.total} tests pass</span>`,
  });

const communityTile = (port) =>
  tile({
    search: `${port.name} ${port.replaces.join(" ")}`,
    href: port.source,
    name: port.name,
    badge: "Community",
    replaces: port.replaces.join(" and "),
    install: `pip install ${port.name}==${port.version}`,
    note: port.note,
    warning: port.warning,
    meta: html`<span class="text-muted">Speed not measured by us yet</span>`,
  });

const directory = ({ community, communityChecked }, built) => html`<section id="directory" class="band">
  <div class="wrap py-20">
    <h2 class="title">Every Rust port we list</h2>
    <p class="lead mt-4">
      Ours, plus ports by other people. We reviewed each community port's source, origin and known advisories on
      ${formatDate(communityChecked)}, at the version shown.
    </p>
    <div class="mt-8 flex flex-wrap items-center gap-x-6 gap-y-3">
      <label class="field grow sm:max-w-md" for="search">
        Search by library
        <input id="search" type="search" autocomplete="off" placeholder="e.g. sqlparse" />
      </label>
      <p class="text-muted sm:self-end sm:pb-3" role="status" data-count>${built.length + community.length} ports</p>
    </div>
    <ul class="mt-8 grid gap-4 sm:grid-cols-2 lg:grid-cols-3" data-tiles>
      ${built.map(ourTile)} ${community.map(communityTile)}
    </ul>
    <p class="mt-8" data-empty hidden>Nothing listed for that yet. <a class="link" href="#request">Request it</a>.</p>
    <p class="mt-8 max-w-3xl text-sm text-muted">
      A review is not a guarantee. We read code without running it, some large ports only in part, and did not open the
      compiled packages. Newer versions have not been reviewed.
    </p>
  </div>
</section>`;

const SETUP = `git clone ${REPO}
cd Oxiport
uv venv
uv pip install maturin ruff --group packages/pyspellchecker/pyproject.toml:dev
maturin develop --release -m packages/pyspellchecker/Cargo.toml
pytest packages/pyspellchecker/tests`;

const contribute = html`<section id="contribute" class="band bg-panel">
  <div class="wrap grid items-start gap-x-14 gap-y-10 py-20 lg:grid-cols-[1fr_1.3fr]">
    <div>
      <h2 class="title">Help build it</h2>
      <p class="lead mt-4">Wrote a Rust port yourself? Submit it and we will review it for the directory.</p>
      <div class="mt-8 flex flex-wrap gap-3">
        <a class="button-solid" href="${REPO}/issues/new?template=submit-port.yml">Submit a port</a>
        <a class="button-line" href="${REPO}/blob/main/AGENTS.md">Read AGENTS.md</a>
        <a class="button-line" href="${REPO}/tree/main/packages/pyspellchecker/bench">Run the benchmarks</a>
      </div>
    </div>
    ${terminal(
      "Set up for development",
      html`<pre class="code"><code>${SETUP}</code></pre>
        <button type="button" class="copy -ml-3.5 mt-3" data-copy="${SETUP}">Copy</button>`,
    )}
  </div>
</section>`;

const FAQ = [
  [
    "Do I need Rust installed?",
    "Today, yes. Our tools are not on PyPI yet, so installing builds them on your machine. Once they are published, pip will download a ready-made build and you will not need Rust.",
  ],
  [
    "Will my results change?",
    "They should not. We run the original library's own tests against each port, unedited, and compare both on random input. Any known difference is listed on the tool's page.",
  ],
  [
    "What happens with features you have not ported?",
    "They still work. The tool runs the original Python code for those, at the original speed.",
  ],
  [
    "Is everything faster?",
    "No. Very small calls can take as long as before, because crossing from Python to Rust has a cost. Each tool page shows every measurement, including those.",
  ],
  [
    "Do you maintain the community ports?",
    "No, their authors do. We reviewed the version shown in the directory and link to its source.",
  ],
];

const faq = html`<section class="band">
  <div class="wrap grid gap-x-14 gap-y-8 py-20 lg:grid-cols-[1fr_2fr]">
    <h2 class="title">Questions</h2>
    <div>
      ${FAQ.map(
        ([question, answer]) => html`<details class="faq">
          <summary>${question}</summary>
          <p class="max-w-prose pb-5">${answer}</p>
        </details>`,
      )}
    </div>
  </div>
</section>`;

const closing = html`<section class="rust-band">
  <div class="wrap flex flex-wrap items-center justify-between gap-8 py-16">
    <h2 class="title">Follow along as more tools land.</h2>
    <a class="button-light" href="${REPO}">Star it on GitHub</a>
  </div>
</section>`;

export const homePage = (data, built) =>
  page({
    title: "Oxiport: Rust speed for slow Python libraries",
    description:
      "Drop-in replacements for slow Python libraries, rewritten in Rust. Change one import, see measured benchmarks, and request the next tool.",
    main: html`${hero(built[0], built.length)} ${ticker(data)} ${tools(built)} ${benchmarks(built[0])} ${progress(data)}
    ${request} ${directory(data, built)} ${contribute} ${faq} ${closing}`,
  });
