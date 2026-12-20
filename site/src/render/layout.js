import { html } from "./html.js";

export const REPO = "https://github.com/whoispasindu/Oxiport";
export const SITE = "https://oxiport.whoispasindu.workers.dev";

const PREVIEW_ALT = "Oxiport. Same Python. Rust speed. Drop-in replacements for slow Python libraries.";

const LINKS = [
  ["Tools", "/#tools"],
  ["Benchmarks", "/#benchmarks"],
  ["Progress", "/#progress"],
  ["Directory", "/#directory"],
  ["Contribute", "/#contribute"],
  ["GitHub", REPO],
];

const logo = html`<a class="flex items-center gap-2.5 font-mono text-lg font-bold" href="/">
  <img src="/favicon.svg" width="26" height="26" alt="" />Oxiport
</a>`;

const navigation = LINKS.map(([name, href]) => html`<a class="nav-link" href="${href}">${name}</a>`);

const themeToggle = html`<button type="button" class="theme-toggle" data-theme-toggle hidden>
  <svg class="sun" viewBox="0 0 24 24" aria-hidden="true">
    <circle cx="12" cy="12" r="4" />
    <path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
  </svg>
  <svg class="moon" viewBox="0 0 24 24" aria-hidden="true"><path d="M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z" /></svg>
</button>`;

const addressTags = (path) => html`<link rel="canonical" href="${SITE}${path}" />
    <meta property="og:url" content="${SITE}${path}" />
    <meta property="og:site_name" content="Oxiport" />
    <meta property="og:image" content="${SITE}/preview.png" />
    <meta property="og:image:width" content="1200" />
    <meta property="og:image:height" content="630" />
    <meta property="og:image:alt" content="${PREVIEW_ALT}" />
    <meta name="twitter:card" content="summary_large_image" />`;

/** Wraps page content in the shared header and footer. A page without a path is kept out of search results. */
export const page = ({ path, title, description, main }) => ({
  head: html`<title>${title}</title>
    <meta name="description" content="${description}" />
    <meta property="og:title" content="${title}" />
    <meta property="og:description" content="${description}" />
    <meta property="og:type" content="website" />
    ${path ? addressTags(path) : html`<meta name="robots" content="noindex" />`}`.toString(),
  body: html`<a class="skip" href="#main">Skip to content</a>
    <header class="site-header">
      <div class="wrap flex flex-wrap items-center gap-x-2 py-2 md:gap-x-8">
        ${logo}
        <nav class="order-last -mx-3 flex w-[calc(100%+1.5rem)] overflow-x-auto md:order-none md:mx-0 md:w-auto" aria-label="Main">
          ${navigation}
        </nav>
        <div class="ml-auto flex items-center gap-1 sm:gap-2">
          ${themeToggle}
          <a class="button-line !min-h-11 !px-3 text-sm sm:!px-4" href="/#request">Request a tool</a>
        </div>
      </div>
    </header>
    <main id="main">${main}</main>
    <footer class="band border-t border-edge">
      <div class="wrap flex flex-wrap justify-between gap-x-12 gap-y-6 py-10 text-sm text-muted">
        <div class="max-w-md">
          ${logo}
          <p class="mt-3">
            Each tool keeps the license of the library it replaces. Not affiliated with the Rust Foundation or the
            Python Software Foundation.
          </p>
        </div>
        <nav class="flex flex-wrap gap-x-2" aria-label="Footer">${navigation}</nav>
      </div>
    </footer>`.toString(),
});
