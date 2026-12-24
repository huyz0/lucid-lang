/** Where Studio is published. */
export const site = "https://huyz0.github.io/qedo/studio/";

/**
 * The questions that page and server know. index.html names the same number.
 * If one of the two is older, the page reads public repositories by itself.
 */
export const protocol = "2";

/** Whether the page can ask a local server, which may be signed in. */
export const local =
  "document" in globalThis &&
  document.documentElement.dataset.local === protocol;
