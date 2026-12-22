import { html } from "./html.js";
import { REPO } from "./layout.js";

const REQUESTS = `${REPO}/issues?q=is%3Aissue+is%3Aopen+label%3Aenhancement+sort%3Areactions-%2B1-desc`;

/** The form that opens a filled-in request on GitHub. */
export const request = html`<section id="request" class="band bg-panel">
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
        <input id="request-library" name="library" required maxlength="100" autocomplete="off" placeholder="e.g. tabulate" />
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

/** Ways to help. */
export const contribute = html`<section id="contribute" class="band">
  <div class="wrap grid items-center gap-x-16 gap-y-8 py-16 lg:grid-cols-2">
    <div>
      <h2 class="title">Help build it</h2>
      <p class="lead mt-4">
        Everything is open source. Wrote a Rust port yourself? Submit it and we will review it for the list.
      </p>
    </div>
    <div class="flex flex-wrap gap-3 lg:justify-end">
      <a class="button-solid" href="${REPO}/issues/new?template=submit-port.yml">Submit a port</a>
      <a class="button-line" href="${REPO}#development">Set up for development</a>
    </div>
  </div>
</section>`;

const FAQ = [
  [
    "Do I need Rust installed?",
    "No. For our tools, pip downloads a ready-made build for Linux, macOS or Windows. A few community ports do need Rust, and the list says which.",
  ],
  [
    "Will my results change?",
    "They should not. We run the original library's own tests against each port, unedited, and compare both on random input. Any known difference is listed on the tool's page.",
  ],
  [
    "Is everything faster?",
    "No. Very small calls can take as long as before, because crossing from Python to Rust has a cost. The chart and each tool's page show those measurements too.",
  ],
  [
    "Will other tools I use get faster too?",
    "Only where your own code imports the library. A tool such as Sphinx imports the original by itself and keeps using it.",
  ],
  [
    "Do you maintain the community ports?",
    "No, their authors do. We reviewed the version shown in the list and link to its source.",
  ],
];

/** Common questions. */
export const faq = html`<section class="band border-t border-edge">
  <div class="wrap grid gap-x-14 gap-y-8 py-20 lg:grid-cols-[21rem_1fr]">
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
