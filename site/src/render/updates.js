import { html } from "./html.js";
import { REPO, page } from "./layout.js";
import { byDownloads, formatDate } from "./parts.js";

/** The releases of a tool that are on PyPI, newest first. A release gets its date once it is there. */
const released = (tool) =>
  tool.releases
    .map((release, i) => ({ ...release, previous: tool.releases[i + 1] }))
    .filter((release) => release.date);

const reason = (tool, { original, previous }) => {
  if (!previous) return "First release";
  return original === previous.original ? "Improvements" : `Follows ${tool.replaces} ${original}`;
};

const changes = (tool, release) =>
  release.previous
    ? html`<ul class="mt-2 grid list-disc gap-2 pl-5">
        ${release.changes.map((change) => html`<li>${change}</li>`)}
      </ul>`
    : html`<p class="mt-1">${tool.does}. Matches ${tool.replaces} ${release.original}.</p>`;

const entry = (heading, tool, release) => html`<li class="border-t border-edge py-5">
  <h3 class="flex flex-wrap items-baseline gap-x-3 font-semibold">
    ${heading} <span class="text-sm ${release.previous ? "text-patina" : "text-muted"}">${reason(tool, release)}</span>
  </h3>
  <div class="max-w-prose">${changes(tool, release)}</div>
</li>`;

/** The version history on a tool's page. */
export const history = (tool) => {
  const releases = released(tool);
  if (!releases.length) return null;
  return html`<section id="history" class="band bg-panel">
    <div class="wrap grid gap-x-14 gap-y-6 py-16 lg:grid-cols-[21rem_1fr]">
      <div>
        <h2 class="title">Version history</h2>
        <p class="mt-4"><a class="link" href="/updates/">Updates of all tools</a></p>
      </div>
      <ol>
        ${releases.map((release) =>
          entry(html`<span class="font-mono">${release.version}</span> ${formatDate(release.date)}`, tool, release),
        )}
      </ol>
    </div>
  </section>`;
};

/** Every day with a release, newest first. New versions come before new tools. */
const days = (built) => {
  const all = byDownloads(built).flatMap((tool) => released(tool).map((release) => ({ tool, release })));
  const updatesFirst = all.toSorted((a, b) => Boolean(b.release.previous) - Boolean(a.release.previous));
  const byDate = Map.groupBy(updatesFirst, ({ release }) => release.date);
  return [...byDate].toSorted(([a], [b]) => b.localeCompare(a));
};

const packageLink = ({ id, package: name }, { version }) =>
  html`<a class="link font-mono [overflow-wrap:anywhere]" href="/tools/${id}/#history">${name} ${version}</a>`;

export const updatesPage = (built) =>
  page({
    path: "/updates/",
    title: "Updates of all Oxiport tools",
    description: "Every release of the Oxiport packages: new tools, new versions of the originals and what changed.",
    main: html`<section class="band gears">
        <div class="wrap py-14 lg:py-20">
          <h1 class="title">Updates</h1>
          <p class="lead mt-4 max-w-prose">
            Every release of our tools, newest first. When an original library gets a new version, its port follows.
          </p>
          <p class="mt-6"><a class="link" href="${REPO}/commits/main">See every change on GitHub</a></p>
        </div>
      </section>
      <section class="band bg-panel">
        <div class="wrap py-8">
          ${days(built).map(
            ([date, entries]) => html`<section class="grid gap-x-14 gap-y-4 py-8 lg:grid-cols-[14rem_1fr]">
              <h2 class="text-xl font-bold lg:pt-4"><time datetime="${date}">${formatDate(date)}</time></h2>
              <ol>
                ${entries.map(({ tool, release }) => entry(packageLink(tool, release), tool, release))}
              </ol>
            </section>`,
          )}
        </div>
      </section>`,
  });
