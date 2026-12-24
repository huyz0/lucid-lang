/** Where Studio is published. */
export const site = "https://huyz0.github.io/qedo/studio/";

/** How to run Studio on one's own computer. */
const docs = "https://huyz0.github.io/qedo/docs/local-studio/";

/**
 * The questions that page and server know. index.html names the same number.
 * If one of the two is older, the page reads public repositories by itself.
 */
export const protocol = "3";

/** Whether the page can ask a local server, which may be signed in. */
export const local =
  "document" in globalThis &&
  document.documentElement.dataset.local === protocol;

/** Whether the page runs on a local server that it does not fit. */
const mismatched =
  !local &&
  "document" in globalThis &&
  "local" in document.documentElement.dataset;

/** How to open private repositories from a page that cannot. */
export const privateAdvice = mismatched
  ? "To open private ones, or one on Bitbucket, save your models, stop Studio in the terminal, run git pull and then npm start. If you built Studio yourself, build it again first."
  : `To open private ones, or one on Bitbucket, <a href="${docs}" target="_blank" rel="noopener">run Studio on your computer</a>.`;
