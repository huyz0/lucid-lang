# Documentation site

A [Docusaurus](https://docusaurus.io) site that shows the Markdown files of this repository, with Studio in its `studio/` folder.

```sh
npm ci
npm start          # preview while you edit
npm run build      # the finished site, in build/
npm run typecheck
QEDO=../../target/release/qedo npm test
```

Build [Studio](../studio/README.md) first to try the links to it. The tests use Google Chrome. Set `CHROME` to the path of another Chromium.

## Change a page

Most pages are copies, so edit the original. [`pages.ts`](pages.ts) lists each file, any sections to leave out, and the menu. [`prepare.ts`](prepare.ts) copies them into `docs/generated` and turns links into site links, or GitHub links for files that the site does not show. A broken link or anchor stops the build.

The reference is moving to pages of its own, `docs/language/…`, and others in `docs` such as `docs/properties.md`, because the files in `skills/qedo/references` are also the agent skill, which has to be short. In `pages.ts`, `language.replaced` says which section of `language.md` has such a page, and `written` which other files of the skill have one. A change to the language belongs in both. [`reference.ts`](reference.ts) lists these pages, and the section that explains each row of the tables in the skill, each keyword of the lexer and each built-in function. `test-reference.ts` checks that each of those sections has text and an example, and runs the examples:

- Every heading has an anchor (`{#name}`) and starts afresh. A `qedo` block is a whole model, or a fragment that is added to the last model below the same heading, or to an empty one. One with a `title` can be used by later ones, with `use` and that name.
- An example has to pass its check. If it fails, has an action that never happens or is `Incomplete`, a `text` block below it must show at least one whole line about each of these. A fragment without steps may be in a deadlock.
- In a table with the columns **Write** and **You get**, each row is a rule. `error:` and a message on the right stands for a mistake. In one with the columns **Type** and **A value**, each row is a variable.
- In a table with the columns **Rule** and **Result**, each row is a rule with `✓ holds`, `✗ fails` or, for a mistake, `✗ error`. If the section has no model, it uses the last one that stands directly below a `##` heading. In one with **I want to say…** and **Rule**, each row has to compile. In one with **Event**, each event has to happen.
- In a table with the columns **Qedo says** and **You may have written**, each message has to come from a model in `mistakes` in `reference.ts`. In one with **Setting**, each of them has to work below `check:`, in one with **Line in the block** below `view:`, and in one with **Qedo prints**, an example has to print each of them. `docs/checking.md` has to name each option of `qedo check`.
- Any other table needs its first column in `words` in `reference.ts`. Nothing tests those.

The home page (`src/pages/index.tsx`) and the pages in `docs/`, outside `docs/generated`, are written for the site. The lessons in `docs/learn` teach the basics with one small world, a cookie jar. Those in `docs/connect` show the code of [`examples/cookie-jar`](../../examples/cookie-jar), and the tests compare the two. `sh examples/cookie-jar/test.sh` runs that code. In the same way, the pages in `docs/cases` that run a test show the code of [`examples/practical-cases`](../../examples/practical-cases) and [`examples/database-cases`](../../examples/database-cases).

A `qedo` block that starts with `model "…"` gets an **Open in Studio** link, unless it uses another file or the library. The tests check each of those models with `qedo check`. On the pages written for the site they also compare each `text` block that starts with ✓ or ✗ with what `qedo check` prints for the model above it.

`node draw.ts` draws the pictures on `docs/views.md` from the models there. Build `web/qedo-render` first (`npm ci`, then `npm run build -w qedo-react -w qedo-render` in `web`). Do this after a change to those models or to the drawings: CI compares them. It also tries each line of the table there, with and without it, against the column for `qedo-render`.

The colours are Studio's greys with one blue accent, without green. They are in `src/css/custom.css` and `src/code-theme.ts`. The icon has its own colours, in `static/img/logo.svg`; `web/studio/index.html` holds two copies of that drawing.

## Publish

Every merge to `main` publishes [the site](https://huyz0.github.io/qedo/) and [Studio](https://huyz0.github.io/qedo/studio/). The **Publish site** workflow builds and tests both first, so a failure leaves the published site as it was. To publish by hand, choose **Run workflow** on `main` in **Actions → Publish site**.

The repository's **Settings → Pages → Source** must be **GitHub Actions**.
