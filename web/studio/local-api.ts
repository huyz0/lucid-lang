// What the page may ask the local server, and how the server answers.

export interface Answer {
  status: number;
  /** The text of a file or a list, or a sentence for the reader if it failed. */
  body: string | Uint8Array;
}
export type Api = (
  path: string,
  asked: URLSearchParams,
  signal: AbortSignal,
) => Promise<Answer>;

/** Ends a question. The page shows the message, so it never holds a token. */
export class Refusal extends Error {
  readonly status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

/** Studio does not show larger files. */
export const largest = 1_000_000;

/**
 * Owners, names, commits and paths become part of an address that is asked with
 * a token, so none of them may lead anywhere else.
 */
export function readQuestion(asked: URLSearchParams) {
  const get = (name: string) => asked.get(name) ?? "";
  const dots = /^\.{0,2}$/;
  const part = (name: string) => {
    const text = get(name);
    if (!/^[\w.-]+$/.test(text) || dots.test(text))
      throw new Refusal(400, "This is not the name of a repository.");
    return text;
  };
  return {
    owner: part("owner"),
    name: part("name"),
    get ref() {
      const ref = get("ref");
      // Git does not allow such names, so there is no such branch either.
      if (ref.split("/").some((piece) => dots.test(piece)))
        throw new Refusal(422, "");
      return ref;
    },
    get commit() {
      const commit = get("commit");
      if (!/^[0-9a-f]{40}$/.test(commit))
        throw new Refusal(400, "This is not a commit.");
      return commit;
    },
    get path() {
      const path = get("path");
      if (path.split("/").some((piece) => dots.test(piece)))
        throw new Refusal(404, "");
      return path;
    },
  };
}
export type Question = ReturnType<typeof readQuestion>;
