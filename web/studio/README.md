# Qedo Studio

Open `dist/index.html` directly in Chrome after building. The single file includes
the editor, fonts, examples and Rust checker. No server is needed. Each page
keeps its own drafts and saved snapshots in JavaScript memory. Reloading or
closing the page clears them. Save to disk to keep your work. Opening a file
does not send it to a server.

| Action     | Windows      | Mac |
| ---------- | ------------ | --- |
| Open files | Ctrl+O       | ⌘O  |
| Save       | Ctrl+S       | ⌘S  |
| Save As    | Ctrl+Shift+S | ⇧⌘S |

Select **Open** or drop one or more UTF-8 `.qed` files anywhere in Studio.
Editing the source or visual model changes the same draft. A dot marks
unsaved edits. Switching drafts keeps edits, and Studio asks the browser
to warn before leaving with unsaved changes.

With writable file access, **Save** updates the original file after permission
is granted. Studio checks for external edits before writing. Use **Save As**
from the arrow beside Save to choose a new location. Other browsers use
a download instead. Check your Downloads folder before closing the tab
because the browser cannot confirm whether you kept a download.

The Save menu also contains **Save snapshot** and **Restore snapshot**.
Snapshots live only in the current tab. Restoring one replaces the draft
after confirmation and leaves the disk file alone. Renaming a linked draft
detaches it from its original file so the next save uses the new name.

- Use **+** to create a model. Double-click its name in the sidebar or editor tab, or focus it and press **F2**. Type a name and press **Enter** to rename or **Escape** to cancel.
- Drag panel dividers to resize the sidebar, specifications, editor and validation panes. Double-click to reset a divider. With a divider focused, use arrow keys to resize or Enter to reset.
- Source lines scroll horizontally by default. Use **Toggle word wrap** next to Copy to wrap lines across open drafts. Layout and wrapping preferences last until reload.
- Suggestions appear while typing. Open them manually with **Ctrl+Space** or **Alt+/** on Windows and **Control+Space** or **Option+/** on Mac. Use **Option+/** if macOS reserves Control+Space for switching input sources.
- Try `Client[1].` to see actor members or `light == ` to see matching enum values. The checker uses the current draft and scope. Incomplete declarations can limit the available suggestions. The preview shows types, signatures, comments and declaration lines when available.
- Use **↑** and **↓** to browse suggestions, **Enter** or **Tab** to accept and **Escape** to dismiss. Pick a snippet to insert a template, then use **Tab** and **Shift+Tab** to move between fields.
- Edits trigger a check after 550 ms. **Ctrl Enter** checks immediately. Hover over a wavy underline to read the checker message and any suggested fix.
- Use **F8** and **Shift F8** to cycle through problems. Click the error or warning count to jump to the first of that kind. Press **Esc** to dismiss a diagnostic.
- Choose **Fix** in Validation, click a lightbulb in the gutter or beside an Outline or builder badge, or press **Alt Enter** or **Ctrl .** on a fixable line. Collapsed Outline and builder groups collect fixes from their children. The issue icon still jumps to the source. Use the arrow keys to preview edits, Enter to apply, Esc to cancel, and Ctrl Z to undo. Studio checks the revised source immediately. Suggestions cover checker spelling hints, common syntax errors, reversed numeric bounds and unsupported checker settings. Problems that require deciding how the model should behave may have no quick fix.
- Gutter icons, scrollbar markers, and badges on outline and builder items jump to the relevant source. Collapsed groups show issues inside them. These cues require a source location from the checker.
- The editor lightbulb also offers **Fix all in this specification**. **Fix all occurrences** appears for repeated matching errors or warnings and reviews only those occurrences across this file.
- **Fix all** in Validation reviews fixes for the current specification. For a smaller scope, open a lightbulb on a group with multiple issues in the Outline or builder and choose **Fix all in this group**. The review combines changes per line. Uncheck edits to exclude them, choose between alternatives, and resolve overlapping edits before applying. Issues without a fix remain for manual review. **Ctrl Z** undoes the applied batch.
- The speech bubble beside Find toggles inline messages for the session. They start off. When multiple problems share a line, Studio shows one message and the remaining count.
- Click a validation error or failed property to reveal its source and matching builder node. If syntax prevents a visual match, the editor still highlights the reported line.
- Choose **Replay report** to open a local JSON snapshot exported by
  [qedo prove or verify](../../design/implementation-bindings.md#phase-8--source-linked-replay-and-diagnostics)
  with `--studio`. Use the location buttons under the editor to inspect the
  original guard, snapshot, writes and contract directives. Reports include
  full host source. Changing the draft disconnects the snapshot until the
  original model text is restored.
- Open `crossing.qed` and choose **Replay** beside the failed property to inspect the counterexample.
  Use Reset to leave the trace. Graph playback follows the first outgoing edge.
  Use Inspector to choose other outgoing transitions.
- Outline links and highlighting are based on source patterns. The Rust checker
  supplies diagnostic messages and verdicts. Checks stop after 15 seconds.
  Studio draws small models directly and opens the grouped explorer for
  graphs above 64 states.
  Studio uses Dagre to reserve space for nodes and transition labels. Drag
  the background to pan. Use **Fit** to see everything or zoom for detail.
  **Labels** defaults to off above 12 transitions. Hover over an edge to read its name.

## Grouping by value

In **State graph → Group by**, choose a global variable, actor copy, actor
field or saved group. This menu is temporary. Use **Manage groups** or
**Builder → Appearance → State groups** to add, edit or remove a saved
rule. For a custom expression, choose **Custom expression** and enter a
Qedo expression. **Apply** writes one undoable source edit. Selecting a
group line in the editor reveals the corresponding form.

Open `transfer.qed` for three ways to look at the same reachable states.

```qedo
view:
    group AliceBalance = alice
    group FirstTransfer = Transfer[1]
    group Balances = (alice, bob)
```

The first named rule is the default after validation. A group name must
be a unique identifier within the view rules. A direct actor selection
groups by declared local variables, process position, and lifecycle flags.
Choose an individual field such as `Transfer[1].a` for a narrower view.
Expressions may also return predicates, tuples and other Qedo values.
An expression that fails to evaluate for a particular state puts that
state in **Undefined**.

Equal values share a group. When there are more than eight distinct
values, expand a range of values to narrow the view. Expand a single
value to inspect its members in original state ID order. **Go to state**
keeps the grouping and opens the appropriate groups. Filters and graph
navigation leave the checked transitions and verdicts unchanged.

### Nested groups

A top-level comma adds a level. Parentheses keep a tuple or function call
together as one value. For example, open `transfer.qed` and choose
**Group by → Investigation**.

```qedo
view:
    group Investigation = alice, Transfer[1], alice + bob == 100
    group Balances = (alice, bob)
```

The first rule groups by Alice's balance, then the first transfer's local
state, then whether the balances add to 100. The second uses one combined
key. In **Manage groups**, use **Add level**, the up and down arrows and
the remove button to edit the hierarchy. Choose **Apply** to update an
existing rule, or **Add group** for a new one.

Click a group node to open a container around its children. Click the
container heading to collapse it, or focus either control and press Enter
or Space. The number beside each heading counts visible states. Opening
or closing a group rearranges the diagram and reroutes links between
the visible nodes. **Branches** shows the same hierarchy and
lets you open or close individual branches, or toggle an entire visible
level. Collapsing a parent remembers open descendants. Siblings stay
independent. **Collapse** closes the most recently opened visible branch.
**Reset view** clears the expansion choices. **Go to state** opens the
path to the selected state while retaining other open branches.

Drag a node to reposition it, or drag a container's heading or background
to move the whole branch. Drag empty canvas space to pan. Links reroute
as you move. Reopening a branch restores its children's positions, including
moves made while the branch was closed.

### Saving graph positions

After dragging, click **Save layout** beside **Labels**. Studio adds one
positions map for the active grouping to the specification. Further drags
update that map on release. Use **Ctrl Z** to undo a change. Click the
layout save button again to capture a different set of open branches or
page. Unsaved layouts are temporary and disappear on revalidation.

```qedo
view:
    graph as positions {
        "S0": "80, 100",
        "S1": "310, 100",
        "S2": "190, 250"
    }
```

Coordinates are center points in graph units, independent of zoom. Edit
the quoted x, y pairs directly. Positive x moves right and positive y
moves down. Clicking a positions rule opens its graph. Use **Restore
automatic layout** to remove only that map. **Reset view** keeps saved
coordinates. Use **Save** to write the updated specification to disk.
Keep the updated source to reload the layout in a new session.

A named grouping uses a target such as `"@Clients" as positions`.
Variable and actor groupings use their quoted picker keys. Studio generates
the paths for you. For example, `G0:0:5/G1:1:4/S7` locates state 7 inside
two nested groups. Each child uses coordinates relative to its immediate
parent. Editing a parent moves its descendants together. Group IDs encode
the level and half-open rank interval. Range IDs use an R prefix. The
open, page and ranges entries restore exploration context. The same source
map applies across sweep results. If model changes reorder states or group
members, review the positions or restore automatic layout and save again.

The diagram shows up to twelve groups or states per page. Arrows in the
toolbar switch pages. Context nodes combine the preceding and following
groups so their transitions stay visible. The branch list shows unfiltered
sizes, while graph counts reflect the current filters.

### Orthogonal routing and alignment

Use the right-angle arrow beside **Labels** to switch between direct and
orthogonal routing. Orthogonal routes use horizontal and vertical segments.
Studio adds corners between your bend points and recalculates them when
nodes or groups move. The round handles are the points you control.
Switching back to direct routing keeps those points.

The magnet toggles snapping for nodes, groups and transition points.
Dashed guides show nearby centers, matching edges and other bend points.
Hold **Alt** while dragging to bypass snapping. The snap distance stays
consistent as you zoom. Snapping is a Studio preference for the current
session.

Click **Save layout** to include the active routing style in the grouping's
positions map. On a saved layout, switching the style updates the source.
You can also edit `"routing"` directly. Use `"orthogonal"` for right angles
or `"direct"` for the original behavior. Omitting it defaults to direct.

### Choosing connection points

Hover over a transition or its label to reveal both endpoint handles.
Click the line to keep the handles visible. Drag either handle along its
node or collapsed group. If a transition crosses an expanded group
boundary, you can also attach that end to the enclosing frame. These
choices affect the diagram only. The source and destination states stay
the same.

With snapping on, each side has targets at 25%, 50% and 75%. Hold **Alt**
to place the handle between targets. Double-click the endpoint or focus
it and press **Delete** to restore automatic attachment for that end.
Both direct and orthogonal routing honor the selected points.

Use **Save layout** to write the attachments to the current grouping's
positions map. A `ports` value lists source first, then destination.
For example, `"top 25% | auto"` pins the source one quarter of the way
across its top edge and leaves the destination automatic. Percentages
increase from left to right or top to bottom, with space reserved for
rounded corners. Studio prefixes a frame attachment with its group ID,
as in `"auto | G1:1:4@left 50%"`. Edit either side of the separator to
update the graph.

### Custom connection points

Choose **Edit connection points** (the plus inside a circle) beside
the magnet. Click the border of a state, collapsed group or expanded
frame to add a diamond. Type a name or accept the suggestion with **Enter**.
Hover over a diamond to see its name. Double-click the diamond or focus it
and press **F2** to edit the name inline. **Enter** saves and **Escape**
cancels. Drag to move the point or select it and press **Delete** to remove
it. Select **Done** to return to ordinary graph editing.

With snapping on, drag a transition endpoint to a diamond. Several
transitions can share a point. They follow it as you reposition it.
Deleting the point returns those endpoints to automatic placement and
keeps the other ends and manual bends intact.

Click **Save layout** to write the points and their references to the
specification. Later changes update the saved layout on release.

```qedo
view:
    graph as positions {
        "point S0.send": "bottom 33%",
        "point S1.receive": "left 60%",
        "ports S0>S1:0:0": "S0.send | S1.receive"
    }
```

Studio suggests names such as `p1` and `p2`. Names must be unique within
a state or group. Use letters, digits and underscores, starting with a
letter or underscore. Renaming a point in the graph or editing the name
after the dot in its declaration updates all linked endpoints in that
layout, including transitions hidden by collapsed groups. A point on
`G1:1:4`, for example `G1:1:4.p1`, stays on that group when the frame
is expanded or collapsed.

### Editing transitions

In orthogonal mode, hover over a segment to see its movement direction.
Drag a horizontal segment up or down, or a vertical segment left or right.
Studio adds short connectors at the endpoints and merges redundant corners
when neighboring segments line up. Hold **Alt** to bypass snapping. Use
**Shift-drag** to insert a single point instead. Turn off **Labels** to
reach a segment hidden under its name.

In direct mode, drag any segment to insert a bend. In either mode, drag a
round handle to move it, or double-click to remove just that point. You can also
focus a handle and press **Delete** or **Backspace**. Double-click the
line away from the handles to reset the whole route.

Turn on **Labels** and drag a name to place it independently. A dashed
line connects a detached name to its transition. Double-click the label
to restore its automatic position without changing the bends.

Click **Save layout** to store the edits in the same positions map as the
nodes. Once saved, dragging updates the source on release. For example,
the following rule routes a transition above its endpoints and moves its
label a little further up.

```qedo
view:
    graph as positions {
        "routing": "orthogonal",
        "ports S0>S1:0:0": "top 50% | top 50%",
        "bend S0>S1:0:0": "-65, -80 | 65, -80",
        "label S0>S1:0:0": "15, -110"
    }
```

A segment drag records the resulting corners in the same bend list and
adds a matching `ports` entry. Segment drags preserve named attachments.
Numeric x, y pairs specify offsets from the corresponding node centers.
Edit the corners to adjust the route. Studio adds connecting elbows if
your points no longer line up.

Separate bend points with `|` in travel order from source to destination.
A single x, y pair still works. Each pair, including the label, is an
offset from the midpoint between the nodes' centers.
A self-loop uses its node's center. Each key identifies the directed
endpoints, the zero-based action unit index, and the zero-based occurrence
for that action and direction. Studio generates the keys, including group
IDs, when you drag. Edit the numbers to fine-tune placement. A saved
route returns when its endpoints reappear after expanding a group.
If you reorder actions or change how states are enumerated, review the
saved mappings.

## Exploring large graphs

Open **parking-garage.qed → State graph** for a model with 1,025 states.
With no saved groups, the overview partitions checker state IDs into eight ranges. These are
navigation groups, not claims that the states have equivalent behaviour.

- Click a group or focus it and press Enter to expand it. Earlier and later
  ranges stay visible as dashed context groups. **Collapse** moves up one
  level. **Reset view** clears the filters and returns to the overview.
- Enter a state ID such as `S999` in **Go to state** to clear filters and
  reveal that state. Click an individual node to inspect its values and
  outgoing steps. The inspector pages through 50 transitions at a time.
- Filter by initial, branching or terminal states, and optionally by action.
  Branching means two or more real outgoing transitions. Terminal means
  the checker expanded the state and found no real outgoing transition.
  State filters affect the drawing. The action filter also limits outgoing
  steps in the inspector and playback.
- Hover over a group for its internal transition count. Links between groups
  combine transitions in the same direction. **Labels** shows names and counts.
  Filtering never changes validation results.

Large graphs stay encoded in the validation worker until the next edit or
check. Studio requests up to eight subdivisions plus two context groups,
and decodes individual states on demand. Filters scan the stored graph in
the worker. The checker’s exploration bounds, available memory and Studio's
15-second validation timeout still apply. A partial exploration shows the
states reached so far. Standalone JSON exports retain their inline size limit.

## Appearance

**Builder → Appearance** edits the specification's `view` block. Select a
named colour or click a swatch to pick a hex colour. Choose **Default** to
remove an override. Click a line reference to reveal the matching source.
Edits are undoable, and typing a rule in the editor updates the panel.

```qedo
view:
    Phase as colours {idle: "slate", waiting: "amber", served: "green"}
    Client.state as state colours {waiting: "#c08233"}
    Client.Ask as transition {colour: "blue"}
    state when Client[1].state == served and Client[2].state == served as colour "green"
```

Open `request-reply.qed` to try the actor example. Try `traffic-light.qed`
for a shared enum palette, `crossing.qed` for boolean overrides, or
**Majority vote** for a rule that uses a definition.

- Named colours are slate, blue, mint, green, amber, yellow, orange and red.
  Studio blends three- or six-digit hex colours toward the theme foreground.
- The last matching condition wins. Otherwise the last applicable variable
  palette takes priority over type palettes. Mixed type colours leave the
  combined node neutral. Inspector values keep their individual colours.
- The checker evaluates conditions on concrete states. A builder card can
  represent several states. It gets a conditional colour only when they agree.
- Only named actions appear in the transition picker. Qualify an actor action
  with its owner to colour every copy. Existing layout hints such as
  `net as queue` can share the same block.

## Open a GitHub repository

Choose **GitHub**, enter `owner/name` or paste an address from github.com, and
pick a model. Studio lists every `.qed` file at one commit, with folders of
tests last. It skips the folders that the command line skips, such as
`node_modules` and `target`. An address of a branch, folder or file works too,
and so does `owner/name@branch`.

- The browser reads the files straight from GitHub. GitHub sees your IP address
  and what you open. Studio asks it for nothing until you open a repository or
  follow a link to one.
- A model that [refines another file](../../design/refinement.md) is checked
  against that file from the same commit.
- Models open as drafts. Studio cannot write to GitHub, so use **Save** to keep
  your edits. The menu of a model shows it on GitHub and copies a link to it.
- The link that Studio copies names a commit. GitHub also finds commits of
  forks under the address of the original, so such a link can show a version
  that the owners of the repository never had.
- Only public repositories work. GitHub allows 60 requests an hour from one
  address without signing in, and opening a repository takes about two.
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

## Link to an example

Add `#example=` and a name to Studio's address to open that model, such as
`index.html#example=transfer`. The names are the files in the sidebar
(`traffic-light`, `bank`, `crossing`, `transfer`, `request-reply`,
`pipeline`, `parking-garage`) and the lessons under **Examples** (`retry`,
`peterson`, `philosophers`, `buffer`, `lost-update`, `two-phase` and `quorum`). If the reader has edited
that model, the link opens a fresh copy beside it.

A link can also carry the model: `#name=door&source=` and the text, encoded
as in a query string. The part after `#` stays in the browser, so the server
never sees the model.

## Publish on GitHub Pages

Studio is published with the [documentation site](../docs/README.md), in its
`studio/` folder. It is one static file, so any other static host works as
well. Copy `dist/index.html` there. The checker runs in the reader's browser,
and models are never uploaded.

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
- `npm test` runs the quick-fix rules and browser smoke tests against the last
  build using Google Chrome. Preview screenshots go to `dist/`. CI runs these
  tests after linting and building Studio.
- `npm run test:replay -- <directory>` runs the additional replay suite with
  native bank reports generated by `bank-reports.sh`. CI type checks and lints
  the replay suite without requiring local bank logs.

After frontend edits run the build and tests. Studio uses TypeScript strict
mode with `noImplicitAny`, `strictNullChecks`, `noUncheckedIndexedAccess` and
`exactOptionalPropertyTypes` enabled. Handle missing draft data locally and
reserve the checks in `guards.ts` for required values. Shared editor,
builder and checker types live in `types.ts`. Graph and routing types live
in `geometry.ts`.

## Visual builder

Start in **Builder** with the traffic light or create a file with **+**.
Click a visual node to highlight and reveal its source. Click an Outline item,
source line or line number to open the matching builder view and highlight
the node. Use the Outline chevrons to collapse or expand actors, processes,
named steps, loops, conditions and branches. With an entry focused, use
Up and Down to move through visible entries, Left to collapse or go to the
parent, Right to expand or visit the first child, and Enter to navigate.
Selecting a visual node or source line opens the matching outline path.
Entries without a visual node still reveal their source block.
State declarations and transitions open State Machine. Actor and channel
declarations open System. Process statements open Flow, while multiline
expression continuations, definitions and properties open Expressions.
Blank lines and comments leave the current view in place. The editor opens
folded source ranges and the builder expands nested groups, switches
process owners or state variables, and pans the canvas as needed.

### Inline renaming

Place the cursor on a declaration or one of its uses in the editor and press
**F2**. Studio selects the name in place and highlights the other references.
In Builder or Outline, double-click a name or focus it and use the same shortcut.
On Mac, **Control Command R** also works without the function keys.
Edit the selected text directly. **Enter** applies the rename, **Escape**
cancels it and **Ctrl Z** (**Command Z** on Mac) undoes the rename and linked changes together.
Invalid names have an underline. Hover to see the reason.

The row above the canvas lists types, constants, definitions, properties,
global variables, and actions and variants without a visible arrow or card.
Other action names are on the arrows. System cards show
actors, channels, local variables, actions, processes and named steps.
Long names expand the card as you type. In Flow you can rename the process
beside its owner and edit a named step directly.

Expand a type in Outline to rename individual states. The editor highlights
the selected variant even when several share one source line. In Expressions,
double-click the name beside the definition or property heading. Property
names can contain spaces and quotes. Studio escapes the quotes in the source.
Renaming the state `red` to `halted` changes a palette entry from
`red: "red"` to `halted: "red"` and preserves the original color.

Renaming updates matching references in expressions, properties, scenarios
and view rules, including actor members such as `Client[1].state` and
`c.state` in a quantifier over `Client`. Comments and quoted text stay
intact. The checker resolves declarations and references in the current
document using its parsed syntax tree and lexical scopes. Studio checks
the proposed source again and rejects changes that would cause a reference
to bind to a different declaration. If syntax is incomplete or a receiver
cannot be resolved unambiguously, fix that before using F2.

Replacing a declaration identifier in one valid editor edit also updates
its references. Whole-file pastes and edits to individual uses remain
ordinary text edits. For a staged rename with cancellation, use F2.

Qedo processes are anonymous. Studio keeps a display name on the header
as `process: # @name HandleRequests`. Editing that comment updates both
views. Named steps use Qedo's `then` syntax and update references such as
`Worker is at ready`. Focus a node button and press **Enter** outside
rename mode to open its full editor.

Click **State** or drag it onto the grid. For a new machine, enter a variable,
type and initial value. Add a second state and drag a side dot onto another
card. You can also click the dot and then click the destination. Name the
action, optionally enter a guard, and confirm. Connect a state to itself
for a loop. A state without an outgoing action may cause a deadlock until
the model is complete.

Double-click an arrow to change its endpoints, name or guard, or remove
the action. Double-click a state name to rename it, or focus the card and
press Enter to make it initial. Remove references before deleting a state. The **Property** form adds an expectation about the selected variable.

Drag the background to pan. Use the percentage button to fit, the layout
button to arrange, and the expand button for a larger workspace. Save and
Load include card positions. Layout changes are separate from source undo.

The editable diagram projects one top-level enum variable at a time.
It recognizes single-line enum types, simple initializers, and top-level
actions with a guard like `when phase == idle` optionally followed by
`and condition`, then a single assignment like `phase = busy`. Other
constructs, including actors and multi-assignment actions, stay in the code
editor. The State graph tab shows reachable states from the actual checker,
which can differ from the declarations visible in Builder.

## System builder

Open **pipeline.qed** for a passing producer/worker model, or
**request-reply.qed** for a lossy network with counterexamples.
Choose **Builder → System** to work on actors and channels in any file.

- Click or drag **Actor** and **Channel** onto the canvas. Drag a card header
  to move it. Double-click its name to rename it or press Enter on the
  focused header to edit all declaration details.
- Double-click a channel's message type to edit a single-line variant declaration.
  Payload expressions and indexed queue references use Qedo syntax.
- Drag an actor port to a channel to send, or a channel port to an actor
  to receive. Choose a standalone behavior or append a process step. Double-click
  the message label to edit its pattern or destination queue.
- Use **Add behavior** for local variables, actions and steps. Drag **Process**
  onto an actor to create a process or append a step. Focus a numbered step and
  press Enter to edit it. Drag a named step onto another named step to reorder them
  within the same process. The entry step stays first.
- Press Enter on a process heading to open Flow. Choose Body for a whole-process edit.
- Both views share one source document, undo history, and Rust checker.
  The System diagram is a source projection, so it can show unreachable
  actions. The State graph shows the checker's reachable states.

## Process flow and lessons

Open **Examples** in the sidebar to preview a commented lesson, copy its code,
or open a fresh editable copy. The seven lessons cover majority voting, bounded retries,
Peterson's algorithm, dining philosophers, a bounded buffer, a lost update,
and a simplified two-phase commit. Lost Update intentionally fails. Select
the failed property to replay it, then try the repair suggested in its comments.

In **Builder → Flow**, select an actor and use **Block** to append a statement
or group. Use **+** inside a group, **Branch** on an if, or **Case** on a match.
Press Enter on a focused row to edit it, wrap it in a loop or condition, or insert before it.
The line number takes you to the source. Drag a grip onto another row to
insert before it, or onto **Add here** to move inside a group. An if carries
its alternatives with it. Moving the only statement out of a group leaves
an explicit `assert true` placeholder so the group has a body.

The visual structure follows indentation and separate header lines. Inline
cases and other unrecognized forms stay editable as source statements. Use
**Expressions** for multiline expressions. The Rust checker
reports invalid conditions and incomplete drafts after each edit.

## Expressions

Open **Examples → Majority vote** to explore a nested predicate. In
**Builder → Expressions**, the picker lists expressions in source order.
Click a source line to follow it or use **ƒx** in Flow to jump directly to
a guard, condition or assignment. The pencil edits a subtree, double-clicking a value
edits an operand, and the operator menus replace operators. Use **+**
to combine, negate, group, call a function, quantify or build a conditional.
**New** creates a definition or property.

The WebAssembly parser supplies byte ranges and operator structure. Studio
maps those ranges to CodeMirror positions and checks the syntax of the
proposed document before applying each visual change as one undoable edit.
Type errors and failing properties appear in Validation. While source syntax
is incomplete the expression pane waits for a parseable document. Some
special forms appear as one editable source fragment. Formatting and replacing
an entire subtree can change whitespace or remove comments inside it. Use
parentheses, brackets or braces for multiline Qedo expressions.

## Editor folding

The source editor and example viewer show vertical guides for nested blocks.
The active scope has a brighter guide. Click a chevron beside a line number
to collapse or expand its block, or click the inline ellipsis to reopen it.
In the editor, use **Ctrl Shift [** and **Ctrl Shift ]** for the current block,
or **Ctrl Alt [** and **Ctrl Alt ]** for all blocks. On Mac use **Command Option [ / ]** for the current block and **Control Option [ / ]** for all blocks. Folding only affects the
display. Validation, visual editing and copying use the complete source.
