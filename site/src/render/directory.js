import { html } from "./html.js";
import { bestResult, copyLine, formatCount, formatDate, formatSpeedup, installCommand, installNote } from "./parts.js";

const row = ({ kind, badge, names, search, href, title, text, meta, warning, action }) => html`<li
  class="port"
  data-kind="${kind}"
  data-names="${names.join("|")}"
  data-search="${`${title} ${search}`.toLowerCase()}"
>
  <div>
    <h3 class="flex flex-wrap items-center gap-x-3 gap-y-1">
      <a class="font-mono text-lg font-bold" href="${href}">${title}</a>
      <span class="badge badge-${kind}">${badge}</span>
    </h3>
    <p class="mt-1">${text}</p>
    ${meta && html`<p class="mt-1 text-sm text-muted">${meta}</p>`}
    ${warning && html`<p class="mt-1 text-sm"><strong class="text-hot">Careful:</strong> ${warning}</p>`}
  </div>
  <div>${action}</div>
</li>`;

const ours = (tool) =>
  row({
    kind: "ours",
    badge: "Ours",
    names: [tool.replaces],
    search: `${tool.package} ${tool.does} ${tool.swap.before}`,
    href: `/tools/${tool.id}/`,
    title: tool.replaces,
    text: tool.does,
    meta: html`<span class="font-semibold text-hot">Up to ${formatSpeedup(bestResult(tool.bench).speedup)}</span> ·
      ${formatCount(tool.upstreamTests.passed)} of ${formatCount(tool.upstreamTests.total)} original tests pass
      ${!tool.published && html`· ${installNote(tool)}`}`,
    action: copyLine(installCommand(tool), tool.published && tool.package),
  });

const theirs = (port) =>
  row({
    kind: "community",
    badge: "Community",
    names: port.replaces.map((name) => name.split(" ")[0]),
    search: port.name,
    href: port.source,
    title: port.replaces.join(", "),
    text: html`<span class="font-mono text-sm">${port.name}</span> ${port.version}. We have not measured its speed.`,
    meta: port.note,
    warning: port.warning,
    action: copyLine(`pip install ${port.name}==${port.version}`),
  });

const planned = (tool) =>
  row({
    kind: "planned",
    badge: tool.status === "building" ? "Building now" : "Planned",
    names: [tool.replaces],
    search: tool.does,
    href: tool.original,
    title: tool.replaces,
    text: tool.does,
    action: html`<p class="text-sm md:text-right"><a class="link" href="#request">Need it soon? Tell us</a></p>`,
  });

const filter = (kind, label, count) => html`<button type="button" class="filter" data-filter="${kind}" aria-pressed="false">
  ${label} <span>${count}</span>
</button>`;

/** Every port in one list, with a box that takes a name or a whole requirements file. */
export const directory = ({ ours: all, community, communityChecked }, built) => {
  const next = all.filter((tool) => tool.status !== "built");
  return html`<section id="directory" class="band">
    <div class="wrap grid items-start gap-x-14 gap-y-8 py-20 lg:grid-cols-[21rem_1fr]" id="progress">
      <div class="lg:sticky lg:top-24">
        <h2 class="title">Is your library here?</h2>
        <div class="mt-6" data-finder hidden>
          <label class="field" for="finder">
            Type a name, or paste your requirements.txt
            <textarea
              id="finder"
              rows="5"
              spellcheck="false"
              autocomplete="off"
              class="font-mono text-sm"
              placeholder="Pygments==2.21.0
sqlparse>=0.5
requests"
            ></textarea>
          </label>
          <p class="mt-2 text-sm text-muted">Your list stays in this browser.</p>
          <div class="mt-5 flex flex-wrap gap-2" role="group" aria-label="Show">
            ${filter("ours", "Ours", built.length)} ${filter("community", "Community", community.length)}
            ${filter("planned", "Planned", next.length)}
            ${filter("all", "All", built.length + community.length + next.length)}
          </div>
          <p class="mt-5 font-semibold" role="status" data-found></p>
          <button type="button" class="button-line mt-3" data-copy="" data-install-all hidden>
            Copy one install command
          </button>
        </div>
        <p class="mt-6 text-sm text-muted">
          Community ports are by other people. We read their code, origin and known advisories on
          ${formatDate(communityChecked)}, without running it and some large ones only in part, so this is not a
          guarantee.
        </p>
      </div>
      <div>
        <ul data-ports>
          ${built.map(ours)} ${community.map(theirs)} ${next.map(planned)}
        </ul>
        <p class="border-t border-edge py-6" data-none hidden>
          No port of that yet. <a class="link" href="#request">Ask us to build it</a>.
        </p>
      </div>
    </div>
  </section>`;
};
