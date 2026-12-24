import { html } from "./html.js";
import { moreButton } from "./more.js";
import { bestResult, formatDate, formatSpeedup, installCommand, installNote } from "./parts.js";

const copyInstall = (command, packageName) => html`<button
  type="button"
  class="copy"
  title="${command}"
  data-copy="${command}"
  ${packageName && html`data-package="${packageName}"`}
>
  Copy install
</button>`;

const row = ({ kind, badge, names, search, href, title, text, note, warning, speed, action }) => html`<li
  class="port"
  data-kind="${kind}"
  data-names="${names.join("|")}"
  data-search="${`${title} ${search}`.toLowerCase()}"
>
  <div>
    <h3 class="flex flex-wrap items-center gap-x-3 gap-y-1">
      <a class="font-mono font-bold" href="${href}">${title}</a>
      ${badge && html`<span class="badge badge-${kind}">${badge}</span>`}
    </h3>
    <p class="text-sm text-muted">${text}</p>
    ${note && html`<p class="text-sm text-muted">${note}</p>`}
    ${warning && html`<p class="text-sm"><strong class="text-hot">Careful:</strong> ${warning}</p>`}
  </div>
  <div class="port-side">
    ${speed && html`<p class="port-speed">${speed}</p>`} ${action}
  </div>
</li>`;

const ours = (tool) =>
  row({
    kind: "ours",
    names: [tool.replaces],
    search: `${tool.package} ${tool.does} ${tool.swap.before}`,
    href: `/tools/${tool.id}/`,
    title: tool.replaces,
    text: tool.does,
    note: !tool.published && installNote(tool),
    speed: html`up to <strong>${formatSpeedup(bestResult(tool.bench).speedup)}</strong>`,
    action: copyInstall(installCommand(tool), tool.published && tool.package),
  });

const theirs = (port) =>
  row({
    kind: "community",
    badge: "Community",
    names: port.replaces.map((name) => name.split(" ")[0]),
    search: port.name,
    href: port.source,
    title: port.replaces.join(", "),
    text: html`<span class="font-mono">${port.name}</span> ${port.version}`,
    note: port.note,
    warning: port.warning,
    speed: "not measured",
    action: copyInstall(`pip install ${port.name}==${port.version}`),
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
    action: html`<a class="link text-sm" href="#request">Need it soon? Tell us</a>`,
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
            ${next.length > 0 && filter("planned", "Planned", next.length)}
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
        <ul id="ports" data-ports>
          ${built.map(ours)} ${community.map(theirs)} ${next.map(planned)}
        </ul>
        ${moreButton("ports")}
        <p class="border-t border-edge py-6" data-none hidden>
          No port of that yet. <a class="link" href="#request">Ask us to build it</a>.
        </p>
      </div>
    </div>
  </section>`;
};
