import { html } from "./html.js";

const FIRST = 8;

/** A button that shows the rest of a long list. Without JavaScript it stays hidden and the whole list shows. */
export const moreButton = (listId) => html`<button
  type="button"
  class="button-line mt-6"
  data-more="${FIRST}"
  aria-controls="${listId}"
  aria-expanded="false"
  hidden
></button>`;
