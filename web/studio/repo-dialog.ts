import {
  account,
  addressOf,
  modelFolders,
  openRepo,
  parseAddress,
  readText,
  type Address,
  type Origin,
  type Repo,
} from "./github.ts";
import type * as T from "./types.ts";
import { elementOf } from "./guards.ts";
import { local, privateAdvice } from "./site.ts";

const shown = 200;
const askingGh = "Asking gh who is signed in…";

/** The dialog that opens a repository and lists its models. */
export function installRepos({
  $,
  icon,
  modal,
  dialog,
  toast,
  load,
}: Pick<T.UI, "$" | "icon" | "modal" | "dialog" | "toast"> & {
  load: (origin: Origin, source: string) => void;
}) {
  let last: Repo | undefined;
  let request = new AbortController();
  let asking = new AbortController();
  dialog.addEventListener("close", () => {
    // The event comes late, when a link may have opened the dialog again.
    if (dialog.open) return;
    request.abort();
    asking.abort();
  });

  function show(start?: { at: Address; model?: string }) {
    modal(
      "Open a GitHub repository",
      '<div id="repo"><label>' +
        (local ? "Repository" : "Public repository") +
        '<input id="repoAddress" required placeholder="owner/name or a GitHub address" autocomplete="off" spellcheck="false"></label>' +
        (local
          ? '<div id="account" role="status"></div><small>Studio only reads. It asks gh for your sign-in, and does not save it.</small>'
          : "<small>Studio reads it straight from GitHub, which sees your IP address and what you open. " +
            privateAdvice +
            "</small>") +
        '<button class="primary" id="repoOpen">Open</button>' +
        '<p id="repoStatus" role="status"></p><div id="repoModels" hidden><input id="repoFilter" type="search" placeholder="Filter by path" aria-label="Filter by path"><div id="repoList"></div></div></div>',
      () => {
        // Trying a link again still opens all that it names.
        if (start && input.value === address) {
          void open(start.at, start.model);
          return;
        }
        const at = parseAddress(input.value);
        if (at) void open(at);
        else report("Enter owner/name or an address on github.com.", true);
      },
    );
    const address = start ? addressOf(start.at) : last ? addressOf(last) : "";
    const input = elementOf($("repoAddress"), HTMLInputElement);
    const filter = elementOf($("repoFilter"), HTMLInputElement);
    const button = elementOf($("repoOpen"), HTMLButtonElement);
    const models = $("repoModels");
    const status = $("repoStatus");
    request.abort();
    function report(message: string, bad = false) {
      // GitHub can ask for an approval, on a page of its own.
      const page = /^(.* )(https:\/\/github\.com\/\S+?)\.?$/.exec(message);
      status.textContent = page?.[1] ?? message;
      if (page?.[2]) {
        const link = document.createElement("a");
        link.href = link.textContent = page[2];
        link.target = "_blank";
        link.rel = "noopener";
        status.append(link);
      }
      status.classList.toggle("bad", bad);
    }

    async function open(at: Address, model?: string) {
      request.abort();
      const active = (request = new AbortController());
      models.hidden = true;
      button.disabled = true;
      report("Reading the list of files…");
      try {
        const { repo, path } = await openRepo(at, active.signal);
        if (active.signal.aborted) return;
        last = repo;
        const wanted = model ?? path;
        if (/\.qed$/i.test(wanted)) await choose(repo, wanted, active.signal);
        else list(repo, wanted);
      } catch (error) {
        if (!active.signal.aborted) report(message(error), true);
      } finally {
        if (request === active) {
          button.disabled = false;
          checkAccount();
        }
      }
    }

    async function choose(repo: Repo, path: string, signal: AbortSignal) {
      report("Reading " + path + "…");
      try {
        const source = await readText(repo, path);
        if (signal.aborted) return;
        dialog.close();
        load({ repo, path }, source);
      } catch (error) {
        if (signal.aborted) return;
        list(repo, "");
        report(
          "Cannot open this model: " + message(error).replace(/\.$/, "") + ".",
          true,
        );
        checkAccount();
      }
    }

    /** What GitHub just showed or refused may be due to a change of sign-in. */
    function checkAccount() {
      if (local && dialog.open) void showAccount($("account"));
    }

    function list(repo: Repo, folder: string) {
      const folders = modelFolders(repo);
      const total = folders.reduce((n, [, paths]) => n + paths.length, 0);
      const name = repo.owner + "/" + repo.name;
      const version =
        (repo.ref === "HEAD" ? "" : repo.ref + ", ") +
        "commit " +
        repo.commit.slice(0, 7);
      const partial = repo.partial
        ? " This repository is so large that GitHub left out part of the list."
        : "";
      if (!total) {
        report("No .qed files in " + name + " (" + version + ")." + partial);
        return;
      }
      report(
        total +
          (total === 1 ? " model in " : " models in ") +
          name +
          " (" +
          version +
          ")." +
          partial,
      );
      models.hidden = false;
      filter.value = folder;
      const render = () => {
        const text = filter.value.trim().toLowerCase();
        const items: HTMLElement[] = [];
        let count = 0;
        for (const [parent, paths] of folders) {
          const hits = paths.filter((p) => p.toLowerCase().includes(text));
          if (!hits.length) continue;
          if (count < shown) {
            const title = document.createElement("b");
            title.textContent = parent || "Top folder";
            items.push(title);
          }
          for (const path of hits)
            if (count++ < shown) items.push(row(repo, path));
        }
        if (count > shown || !count) {
          const note = document.createElement("small");
          note.textContent = count
            ? "Showing " + shown + " of " + count + ". Filter to see others."
            : "No model matches.";
          items.push(note);
        }
        $("repoList").replaceChildren(...items);
      };
      filter.oninput = render;
      // Enter in the filter must not read the repository again.
      filter.onkeydown = (e) => {
        if (e.key === "Enter") e.preventDefault();
      };
      render();
      filter.focus();
    }

    function row(repo: Repo, path: string) {
      const item = document.createElement("button");
      item.type = "button";
      item.innerHTML = icon("FileCode2");
      const name = document.createElement("span");
      name.textContent = path.slice(path.lastIndexOf("/") + 1);
      item.append(name);
      item.title = path;
      item.onclick = () => {
        request.abort();
        request = new AbortController();
        void choose(repo, path, request.signal);
      };
      return item;
    }

    if (local) {
      $("account").textContent = askingGh;
      void showAccount($("account"));
    }
    input.value = address;
    if (start) void open(start.at, start.model);
    else if (last) list(last, "");
  }

  async function showAccount(place: HTMLElement) {
    const again = document.createElement("button");
    again.type = "button";
    again.className = "border";
    again.textContent = "Check again";
    again.onclick = () => {
      place.textContent = askingGh;
      void showAccount(place);
      // The button that had the focus is gone.
      elementOf($("repoAddress"), HTMLInputElement).focus();
    };
    asking.abort();
    const { signal } = (asking = new AbortController());
    let text: string;
    try {
      const { state, login } = await account(signal);
      if (signal.aborted) return;
      if (state === "ready") {
        place.textContent =
          "Signed in" + (login ? " as " + login : "") + " with gh.";
        return;
      }
      text =
        "To open private repositories, " +
        {
          // Windows tells only new terminals where a new program is.
          missing:
            "install gh from cli.github.com, run gh auth login, and start Studio again from a new terminal window.",
          outdated:
            "update gh, which is too old for Studio, and run gh auth login in a terminal.",
          "signed out": "run gh auth login in a terminal.",
        }[state];
    } catch (error) {
      if (signal.aborted) return;
      text = message(error);
    }
    const note = document.createElement("span");
    note.textContent = text;
    place.replaceChildren(note, again);
  }

  if (local) {
    const label = "Open a GitHub repository";
    $("openRepo").title = label;
    $("openRepo").ariaLabel = label;
  }
  $("openRepo").onclick = () => {
    show();
  };

  /** Follows `#repo=owner/name`, with `ref` and `model` if it has them. */
  return (link: URLSearchParams) => {
    const at = parseAddress(link.get("repo") ?? "");
    if (!at) {
      toast("This link does not name a GitHub repository.");
      return;
    }
    const ref = link.get("ref");
    if (ref) at.ref = ref;
    const model = link.get("model");
    show({ at, ...(model ? { model } : {}) });
  };
}

function message(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}
