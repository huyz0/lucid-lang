// Asks a site that hosts repositories, with the sign-in of its command line.
import { Refusal } from "./local-api.ts";

export interface SignIn {
  /** The header to send. Without it a site shows only what is public. */
  authorization?: string;
  /** What the person can do to have one, as the end of a sentence. */
  advice?: string;
}
export interface Reply {
  response: Response;
  body: Buffer;
  /** The sign-in that got this reply. */
  known: SignIn;
}
export type Client = ReturnType<typeof createClient>;

/** Statuses that another sign-in may change. */
const refused = ({ response }: Reply) =>
  [401, 403, 404, 429].includes(response.status);

export function createClient({
  site,
  readSignIn,
  headers = {},
  patience,
}: {
  site: string;
  readSignIn: () => Promise<SignIn>;
  headers?: Record<string, string>;
  /** How long the site may take for one answer, in milliseconds. */
  patience: number;
}) {
  let current: Promise<SignIn> | undefined;
  let asking = false;

  /**
   * All questions share one answer of the command line, which must not run
   * twice at once. `old` is an answer that will not do any more.
   */
  function signIn(old?: Promise<SignIn>) {
    if (current && (current !== old || asking)) return current;
    asking = true;
    current = readSignIn().finally(() => {
      asking = false;
    });
    return current;
  }

  async function send(
    url: string,
    accept: string,
    known: SignIn,
    signal: AbortSignal,
    limit: number,
  ): Promise<Reply> {
    let at = url;
    // Sites send on those who use the old name of a repository.
    for (let hops = 0; ; hops++) {
      const response = await fetch(at, {
        signal,
        redirect: "manual",
        headers: {
          accept,
          "user-agent": "qedo-studio",
          ...headers,
          ...(known.authorization
            ? { authorization: known.authorization }
            : {}),
        },
      });
      const next = response.headers.get("location");
      const away = response.status >= 300 && response.status < 400 && next;
      if (!away) return { response, body: await read(response, limit), known };
      await response.body?.cancel();
      const target = new URL(next, at);
      // The token must not follow to any other server.
      if (target.origin !== new URL(url).origin || hops > 3)
        return { response, body: Buffer.alloc(0), known };
      at = target.href;
    }
  }

  /**
   * Asks the site, and once more if it refuses and there is another sign-in by
   * now. The person may have signed in, or changed the account, since the last
   * time.
   */
  async function ask(
    address: string | ((known: SignIn) => string),
    accept: string,
    signal: AbortSignal,
    limit = Infinity,
    mayChange = refused,
  ): Promise<Reply> {
    let mine = signIn();
    for (let retried = false; ; retried = true) {
      const known = await mine;
      const url = typeof address === "string" ? address : address(known);
      const slow = AbortSignal.timeout(patience);
      let reply: Reply;
      try {
        reply = await send(
          url,
          accept,
          known,
          AbortSignal.any([signal, slow]),
          limit,
        );
      } catch (error) {
        if (error instanceof Refusal) throw error;
        throw new Refusal(
          502,
          slow.aborted
            ? site + " took too long to answer. Try again."
            : "Cannot reach " + site + ". Check your connection.",
        );
      }
      if (retried || !mayChange(reply)) return reply;
      mine = signIn(mine);
      const next = await mine;
      if (next.authorization === known.authorization)
        return { ...reply, known: next };
    }
  }

  /** What to say about a reply that no sign-in explains. */
  function failure({ response: { status } }: Reply) {
    return new Refusal(
      502,
      status >= 300 && status < 400
        ? site + " sent Studio to another site."
        : site + " answered with error " + status + ". Try again later.",
    );
  }

  return {
    ask,
    failure,
    /** The sign-in as it is known, or as it is now. */
    signIn: (fresh = false) => signIn(fresh ? current : undefined),
  };
}

async function read(response: Response, limit: number) {
  const parts: Uint8Array[] = [];
  let size = 0;
  const reader = response.body?.getReader();
  for (let next; (next = await reader?.read()) && !next.done;) {
    size += next.value.byteLength;
    if (size > limit) {
      await reader?.cancel();
      throw new Refusal(413, "");
    }
    parts.push(next.value);
  }
  return Buffer.concat(parts);
}

/** What an answer holds at `path`, or undefined if it has nothing there. */
export function field(body: Buffer | string, ...path: string[]): unknown {
  let data: unknown;
  try {
    data = JSON.parse(body.toString());
  } catch {
    return undefined;
  }
  return at(data, ...path);
}
export function at(data: unknown, ...path: string[]): unknown {
  for (const name of path)
    data =
      typeof data === "object" && data !== null
        ? new Map<string, unknown>(Object.entries(data)).get(name)
        : undefined;
  return data;
}
/** A text of the site to show, or undefined. */
export const words = (value: unknown) =>
  typeof value === "string" && value ? value.slice(0, 200) : undefined;
