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

The language reference is moving to pages of its own in `docs/language`, because the files in `skills/qedo/references` are also the agent skill, which has to be short. `language.replaced` in `pages.ts` says which section of the skill has such a page. A change to the language belongs in both. [`reference.ts`](reference.ts) lists these pages and every element that they explain. `test-reference.ts` checks that each element has an explanation with an example, and runs the examples:

- Every heading has an anchor (`{#name}`) and starts afresh. A `qedo` block is a whole model, or a fragment that is added to the last model below the same heading, or to an empty one.
- A `text` block must be part of what `qedo check` prints for the block above it. An example with a mistake in it needs one.
- In a table with the columns **Write** and **You get**, each row is checked. `error: …` on the right stands for a message.

The home page (`src/pages/index.tsx`) and the pages in `docs/`, outside `docs/generated`, are written for the site. The lessons in `docs/learn` teach the basics with one small world, a cookie jar. Those in `docs/connect` show the code of [`examples/cookie-jar`](../../examples/cookie-jar), and the tests compare the two. `sh examples/cookie-jar/test.sh` runs that code. In the same way, two pages in `docs/cases` show the code of [`examples/practical-cases`](../../examples/practical-cases).

A `qedo` block that starts with `model "…"` gets an **Open in Studio** link. The tests check each of those models with `qedo check`. On the pages written for the site they also compare each `text` block that starts with ✓ or ✗ with what `qedo check` prints for the model above it.

The colours are Studio's greys with one blue accent, without green. They are in `src/css/custom.css` and `src/code-theme.ts`. The icon has its own colours, in `static/img/logo.svg`; `web/studio/index.html` holds two copies of that drawing.

## Publish

Every merge to `main` publishes [the site](https://huyz0.github.io/qedo/) and [Studio](https://huyz0.github.io/qedo/studio/). The **Publish site** workflow builds and tests both first, so a failure leaves the published site as it was. To publish by hand, choose **Run workflow** on `main` in **Actions → Publish site**.

The repository's **Settings → Pages → Source** must be **GitHub Actions**.
