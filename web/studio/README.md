# Qedo Studio

Studio shows a model as code and as pictures at the same time, and checks it while you work. When a rule fails, you can replay the run that breaks it, step by step. It runs in your browser: the Rust checker is part of the page, and your models are never sent to a server.

**Studio keeps drafts in memory only.** Save a model to disk before you close or reload the page.

To start, open **Examples** in the sidebar. It has seven lessons with comments, from a lost update to a simplified two-phase commit. **Lost Update** fails on purpose, so it is a good first one to replay.

## Check and replay

Studio checks the model shortly after each edit. **Validation** lists every rule with its result.

- Choose **Replay** beside a failed rule to walk through the run that breaks it. Each step names what ran and shows every value after it. If the step is an action, Studio also marks it in the code.
- Click an error or a failed rule to go to its line and to its place in the picture.
- **Fix** offers a correction for common mistakes, such as a misspelled name or a range written backwards. **Fix all** lets you review all of them first. A mistake that needs a decision about the design has no fix.
- Open **State graph** to see every state that the model can reach. In **Inspector**, choose any next step to follow a run of your own.

A check stops after 15 seconds. For a larger model use [`qedo check`](../../skills/qedo/references/checking.md) on the command line.

## Debug a run

**Debug** beside a rule steps through its run with the values of every step. The **Debugger** tab also lists the runs of the last check, and lets you choose every step yourself.

- Press `F10` to take a step and `Alt F10` to go back. Under **What can happen next**, choose another step to see where that leads. The run goes on from there.
- Click beside a line number, or press `F9`, to set a breakpoint on an action, a message handler or a line of a process. **Continue** runs to the next breakpoint, the next broken rule or the end of the run.
- **Values** shows variables, actors and channels, and what the step changed. **Watch** an expression such as `x + 1` to see its value at each step.
- Click a step in **The run so far** to look at it, or to go back to it.

An edit ends the run, because the model is checked again. Breakpoints stay with their lines until you close the page.

This is the debugger that [`qedo dap`](https://huyz0.github.io/qedo/docs/debug) runs in other editors. Here it is part of the page.

## Edit the picture or the code

**Builder** draws the model and lets you change it there. The picture and the code are two views of one document: an edit in one shows in the other, and undo works across both. Click something in the picture to find its code, or a line of code to find its picture.

| View              | Shows                                                   | Use it to                                                     |
| ----------------- | ------------------------------------------------------- | ------------------------------------------------------------- |
| **State machine** | the values of one variable and the actions between them | add states, and draw an arrow to add an action                |
| **System**        | actors and the channels between them                    | add actors and channels, and connect them to send and receive |
| **Flow**          | the steps of one process                                | add, move and nest steps, conditions and loops                |
| **Expressions**   | a condition or rule as a tree                           | change one part without breaking the rest                     |

Try `traffic-light.qed` for a state machine, `pipeline.qed` or `request-reply.qed` for a system, and the **Majority vote** lesson for expressions.

A rename changes every use of the name, in rules and views too. Studio refuses a new name that would change the meaning of the model.

State machine draws one enum variable outside an actor, and actions that test it and set it. Anything else stays in the code. The picture shows what the code says, while the state graph shows what can really happen.

## Exploring large graphs

Studio opens a graph of more than 64 states as groups that you can open one by one. Try `parking-garage.qed`, which has 1,025 states.

- Click a group to open it. **Collapse** goes back up, and **Reset view** returns to the overview.
- Enter a state such as `S999` in **Go to state** to jump to it.
- Filter by action, or by states that are first, last or have several next steps.

Without a grouping of your own, the groups are only ranges of state numbers. They do not mean that the states are alike.

## Grouping by value

Groups turn a large graph into a small one that answers a question, such as "what can happen for each balance?" In **State graph**, choose a variable, an actor or one of its fields under **Group by**. States with the same value become one node.

To keep a grouping, save it in the model with **Manage groups**. `transfer.qed` has several:

```qedo
view:
    group AliceBalance = alice
    group FirstTransfer = Transfer[1]
    group Balances = (alice, bob)
    group Investigation = alice, Transfer[1], alice + bob == 100
```

Studio opens with the first one, unless another grouping has a saved layout. Commas make groups inside groups: `Investigation` groups by Alice's balance, then by the first transfer, then by whether the money adds up. Parentheses make one combined value. A state where the expression has no value goes to **Undefined**.

Groups and filters change only the picture, never the result of a check.

## Saving graph positions

You can move nodes and groups, bend arrows and choose where they connect. **Save layout** writes the result to the `view` block, so the picture stays the same for everyone who opens the model:

```qedo
view:
    graph as positions {
        "S0": "80, 100",
        "S1": "310, 100"
    }
```

Studio writes these lines for you. Each grouping has its own layout. If you change the model so that its states get other numbers, choose **Restore automatic layout** and save again.

## Appearance

**Builder → Appearance** gives values, actions and states a colour, and writes the rules to the `view` block:

```qedo
view:
    Phase as colours {idle: "slate", waiting: "amber", served: "green"}
    Client.Ask as transition {colour: "blue"}
    state when Client[1].state == served and Client[2].state == served as colour "green"
```

The last rule makes a state easy to find in a large graph: here, every state where both clients are served. Open `request-reply.qed` to try it. [Views and colours](../../skills/qedo/references/views.md) lists all the rules.

## Replay a run of real code

**Replay report** opens a file that [`qedo prove` or `qedo verify`](../../design/implementation-bindings.md#phase-8--source-linked-replay-and-diagnostics) wrote with `--studio`. It shows a failed proof or a logged run of your program beside the model and the source of the program. The file contains that source, so share it with care.

## Open a GitHub repository

Choose **GitHub**, enter `owner/name` or paste an address from github.com, and
pick a model. Studio lists every `.qed` file at one commit, with folders of
tests last. It skips the folders that the command line skips, such as
`node_modules` and `target`. An address of a branch, folder or file works too,
and so does `owner/name@branch`.

- The browser reads the files straight from GitHub. GitHub sees your IP address
  and what you open. Studio asks it for nothing until you open a repository or
  follow a link to one. In a [local Studio](#run-studio-on-your-own-computer) the
  program in your terminal reads them instead, and also asks GitHub who you are
  when you choose **GitHub**.
- A model that [refines another file](../../design/refinement.md) is checked
  against that file from the same commit.
- Models open as drafts. Studio cannot write to GitHub, so use **Save** to keep
  your edits. The menu of a model shows it on GitHub and copies a link to it.
- The link that Studio copies names a commit. GitHub also finds commits of
  forks under the address of the original, so such a link can show a version
  that the owners of the repository never had.
- On the site only public repositories work. A
  [local Studio](#run-studio-on-your-own-computer) opens private ones too.
  Without signing in, GitHub allows 60 requests an hour from one address, and
  opening a repository takes about two.
- Files over 1 MB, symbolic links, submodules and Git LFS files are not read.
  GitHub shortens the list of very large repositories, and Studio says so.

### Source bindings

If a model has [annotations](../../design/native-annotations.md) that say where
it is implemented, Studio finds the code in the same commit. **Source bindings**
under the checks lists each action with its method, file and line, or says what
is missing. Click a place to read the source, or an action to see its line in
the model. Try `examples/attached/bank.qed` in `huyz0/qedo`.

- The rules are those of `qedo bindings --resolve`. Paths start at the folder of
  the model, and cannot leave the repository. Java, Kotlin, Go, Rust and
  TypeScript are supported.
- Only names are compared. A match does not show that the code does what the
  model says, and names in `@field` are not looked up. Use
  [`qedo prove`](../../design/native-annotations.md#verification-without-application-edits)
  or generated tests for that.
- As in an editor, a path cannot be absolute or go through a link.
- Studio reads just the files that a binding can refer to, and asks first if
  there are more than 60. A narrow `@location` needs fewer.
- Each of those files must be readable. One in Git LFS or above 1 MB stops the
  actions that may refer to it, so leave such files out of the `@location`.

A link opens a repository or one of its models. `ref` is a branch, tag or
commit, and can be left out:

```text
index.html#repo=huyz0/qedo&ref=main&model=examples/two_step.qed
```

## Share a model as a link

Add `#example=` and a name to Studio's address to open that model, such as `index.html#example=transfer`. The names are the files in the sidebar (`traffic-light`, `bank`, `crossing`, `transfer`, `request-reply`, `pipeline`, `parking-garage`) and the lessons (`retry`, `peterson`, `philosophers`, `buffer`, `lost-update`, `two-phase` and `quorum`). If the reader has edited that model, the link opens a fresh copy beside it.

A link can also carry the model: `#name=door&source=` and the text, encoded as in a query string. The part after `#` stays in the browser, so the server never sees the model.

## Publish on GitHub Pages

Studio is published with the [documentation site](../docs/README.md), in its
`studio/` folder. It is one static file, so any other static host works as
well. Copy `dist/index.html` there. The checker runs in the reader's browser,
and models are never uploaded.

## Run Studio on your own computer

This needs git and [Node.js](https://nodejs.org) 24.14 or later, on Windows, macOS or Linux.

```sh
git clone https://github.com/huyz0/qedo
cd qedo/web/studio
npm start
```

Studio opens in your browser. Press `Ctrl C` in the terminal to stop it.

- The first start downloads the page from the site. Later starts look for a newer
  one, and use the copy of the last when you are offline. If you built Studio yourself, `npm start` uses your
  build in `dist/` instead.
- The address contains a key that is new at each start. Do not share the
  address, and use the one that the terminal shows.
- Only programs on your computer can reach Studio, and only with the key.
- The local Studio also opens private GitHub repositories. Install
  [`gh`](https://cli.github.com) and run `gh auth login` once. An old `gh` may need an update. Studio asks `gh`
  for its token when it needs it, only reads with it, and never shows it to the
  page or saves it. The site opens only public repositories.
- `npm start -- owner/name` opens a repository at once.
- `npm start -- --port 8000` uses another port, from 1024 up, and `npm start -- --no-open`
  leaves the browser alone.

## Build from a fresh checkout

Use Rust, clang, Node 24 and npm. From the repository root with the default Cargo target
directory, run the following commands. Match the CLI version to Cargo.lock when
upgrading wasm-bindgen.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
sh web/studio/checker.sh
cd web/studio
npm ci
npm run lint
npm run build
npm test
```

Studio has its own package lock and is independent of the demo workspace.
The browser app, worker, build script and tests share strict TypeScript and
type-aware ESLint settings. Use Node 24 to run the scripts directly. The
compiler checks that TypeScript syntax can be erased without transforming it.
Keep the generated bindings and declarations together in `pkg/`.

- `npm run lint` checks Studio TypeScript with type-aware ESLint rules. CI rejects warnings, unsafe assertions, non-null assertions and explicit `any`.
- `npm run typecheck` checks all Studio TypeScript, including the scripts, without emitting files.
- `npm run build` runs the type checker before esbuild bundles both entry
  points into the standalone `dist/index.html`.
- `npm test` runs the tests of quick fixes, line changes and the page against the last
  build using Google Chrome. Preview screenshots go to `dist/`. CI runs these
  tests after linting and building Studio.
- `node local-test.ts` tests the server behind `npm start` and needs no build
  or packages.
- `npm run test:replay -- <directory>` runs the additional replay suite with
  native bank reports generated by `bank-reports.sh`. CI type checks and lints
  the replay suite without requiring local bank logs.

After frontend edits run the build and tests. Studio uses TypeScript strict
mode with `noImplicitAny`, `strictNullChecks`, `noUncheckedIndexedAccess` and
`exactOptionalPropertyTypes` enabled. Handle missing draft data locally and
reserve the checks in `guards.ts` for required values. Shared editor,
builder and checker types live in `types.ts`. Graph and routing types live
in `geometry.ts`.
