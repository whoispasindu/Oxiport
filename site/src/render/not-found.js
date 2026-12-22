import { html } from "./html.js";
import { page } from "./layout.js";

export const notFoundPage = () =>
  page({
    title: "Page not found",
    description: "This page does not exist.",
    main: html`<section class="band gears">
      <div class="wrap py-24">
        <h1 class="display">This page does not exist.</h1>
        <p class="lead mt-5">The tool may have been renamed, or it is not built yet.</p>
        <p class="mt-8"><a class="button-solid" href="/#directory">See every tool</a></p>
      </div>
    </section>`,
  });
