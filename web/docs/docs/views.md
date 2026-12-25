---
slug: /views
sidebar_label: Drawings and colours
---

# Drawings and colours

A picture often shows faster than words what goes on in a model. Qedo draws one for you without any work. With a `view:` block, you choose the colours and shapes, and what else to show.

A `view:` block never changes what can happen in the model or what the check says. So add one only if it makes the picture easier to read.

## Where you see drawings {#where}

- [Studio](generated/studio-guide.md) draws the model beside its text, in the browser.
- `qedo-render` saves a drawing as a file, for a document or a talk. It is a program in the Qedo repository. [Checking models](checking.md#json-and-pictures) shows how to start it.

The pictures on this page were made with `qedo-render`. Studio looks a little different.

## Kinds of drawings {#kinds}

`qedo-render` can draw five things. Here is the model for the first four, where Ana asks Grandma for a cookie:

```qedo title="ask-grandma.qed"
model "Ask Grandma"

type Letter = Please | Cookie

channel to_grandma: Letter max 1
channel to_ana: Letter max 1

actor Ana:
    var happy: bool = false

    process:
        send Please on to_grandma
        then wait
        receive Cookie from to_ana
        happy = true

actor Grandma:
    on Please from to_grandma:
        send Cookie on to_ana

expect "Ana can get a cookie": possible Ana.happy
```

`--view model` shows who is there, and who sends and receives on which channel:

![Boxes for Ana and Grandma, and below them boxes for the channels to_grandma and to_ana. Arrows show who sends on a channel and who receives from it](/img/views/ask-grandma-model.svg)

`--view sequence` shows one story from top to bottom. Each arrow is a message:

![Ana sends Please to Grandma, and Grandma sends Cookie to Ana](/img/views/ask-grandma-sequence.svg)

`--view timeline` shows the same story as a table, with one column for each step. What changed is yellow:

![A table with the steps of the story and the values after each of them](/img/views/ask-grandma-timeline.svg)

`--view graph` shows every state as a box, and every step as an arrow. It works for models with at most 64 states. For bigger ones, use Studio with [groups](#groups):

![The states of the model with arrows between them](/img/views/ask-grandma-graph.svg)

The fifth one, `--view state`, shows everything at one moment. The pictures below are of this kind. If you write nothing, `qedo-render` draws `model`.

A drawing of a story or a state needs a rule with a story to draw: one with `possible` that holds, a [scenario](events.md#scenarios) that holds, or a rule that a story breaks. Say which one with `--property "Ana can get a cookie"`, and which moment with `--step 2`.

## The `view:` block {#view}

It stands at the end of the model. Each line is a wish for the drawing:

```qedo title="cookie-light.qed"
model "Cookies at a green light"

type Light = red | green

var light: Light = red
var jar: 0..3 = 3

action Switch:
    light = green if light == red else red

action Eat:
    when light == green and jar > 0
    jar -= 1

done when jar == 0

expect "one is left": possible jar == 1

view:
    light as state colours {red: "red", green: "mint"}
    jar as bar
    show eaten = 3 - jar
    eaten as chip colours {0: "slate", 1: "amber", 2: "blue", 3: "red"}
    state when jar == 1 as colour "orange"
```

![The moment with one cookie: the light is mint green, the jar is a bar that is one third full, eaten is 2 on blue, and there is an orange line on top](/img/views/cookie-light.svg)

This made the picture:

```sh
node qedo-render/dist/bin.js cookie-light.qed --view state --property "one is left" -o cookie-light.svg
```

The yellow frame is not from the `view:` block. It shows what the last step changed.

| I want to…                                                 | Line in the block                        | Studio | `qedo-render` |
| ---------------------------------------------------------- | ---------------------------------------- | ------ | ------------- |
| [give the values of a variable colours](#value-colours)    | `light as state colours {red: "red"}`    | yes    | yes           |
| [give numbers colours](#value-colours)                     | `eaten as chip colours {3: "red"}`       | yes    | yes           |
| [give the values of a type colours](#value-colours)        | `Light as colours {red: "red"}`          | yes    | yes           |
| [make a moment stand out](#state-when)                     | `state when jar == 1 as colour "orange"` | yes    | yes           |
| [give an action a colour](#transition)                     | `Eat as transition {colour: "blue"}`     | yes    | no            |
| [show something that is worked out](#show)                 | `show eaten = 3 - jar`                   | yes    | yes           |
| [draw a number as a bar](#bar)                             | `jar as bar`                             | no     | yes           |
| [draw a number as a coloured label](#bar)                  | `jar as chip`                            | no     | yes           |
| [put the copies of an actor in a circle](#ring)            | `Kid as ring`                            | no     | yes           |
| [draw arrows between things](#edges)                       | `likes as edges`                         | no     | yes           |
| [draw rows and columns](#grid)                             | `board as grid`                          | no     | yes           |
| [put states into groups](#groups)                          | `group ByLight = light`                  | yes    | no            |
| [keep the places that you chose in Studio](#saved-layouts) | `graph as positions {…}`                 | yes    | no            |

**Watch out:** in `qedo-render`, you see these lines only with `--view state`. Two of them do a little more: `state when` also colours the boxes of `--view graph`, and `show` also adds a row to `--view timeline`. The other drawings stay the same.

One line can be about several variables: `light, jar as chip`. If two lines give the same thing a shape, the last one counts. It is the same for two lines that give it colours.

**When a line does nothing**, look for a mistake in it. Qedo checks the names in `state when`, `group` and `show`. In the other lines, it doesn’t tell you about a wrong name, value, shape or colour. It also doesn’t tell you if what stands after `state when` isn’t true or false.

## Colours {#colours}

A colour is one of these names: slate, blue, mint, green, amber, yellow, orange and red. Slate is a grey. Or write a number as on web pages, such as `"#d33"` or `"#dd3333"`. If Qedo doesn’t know a name, it takes the usual colour.

### Colours for values {#value-colours}

In curly brackets, say which value gets which colour. The values can be names, numbers, `true` and `false`:

```qedo
type Light = red | green

var light: Light = red
var on_: bool = true
var jar: 0..3 = 3

view:
    light as state colours {red: "red", green: "green"}
    on_ as state colours {true: "yellow"}
    jar as chip colours {0: "red"}
    Light as colours {red: "orange"}
```

- For a number, write `chip colours`, or the drawing has no place for the colour.
- `Light as colours` is for a type. It holds for each variable of this type. Here, `light` has colours of its own, and those win.
- For a variable of an actor, name the actor: `Kid.happy as state colours {true: "green"}`.

### A colour for a moment: `state when` {#state-when}

`state when jar == 1 as colour "orange"` marks each state in which the condition is true. In a drawing with many states, you see at once where they are. If several lines fit, the last one wins.

```qedo
var jar: 0..3 = 3

view:
    state when jar == 0 as colour "red"
    state when jar == 3 as colour "green"
```

### A colour for an action: `as transition` {#transition}

A **transition** is another word for a step from one state to the next. This gives the arrows of an action a colour in Studio:

```qedo
var jar: 0..3 = 3

actor Kid:
    action Eat:
        when jar > 0
        jar -= 1

done when jar == 0

view:
    Kid.Eat as transition {colour: "blue"}
```

## Shapes and extra values {#shapes-and-extra-values}

### Something worked out: `show` {#show}

`show eaten = 3 - jar` puts a value into the drawing that is not a variable. Give it a name that nothing else has. It can use everything that a rule about one moment can use, but not `was` or `last step is`.

```qedo
var jar: 0..3 = 3

view:
    show eaten = 3 - jar
    show half = 6 / jar
```

If there is no answer at some moment, as with `6 / jar` for an empty jar, it is left out there. If you never see the value, look for a mistake in it.

### Numbers: `as bar` and `as chip` {#bar}

A bar is full when the number is as big as its type allows. So the variable needs [a range](language/types.md#range). `as chip` draws the number on a coloured label. A value from `show` has no range, so it can be a chip but not a bar.

```qedo
var jar: 0..3 = 3
var spoons: 0..3 = 1

view:
    jar as bar
    spoons as chip
```

### A circle: `as ring` {#ring}

For friends around a table, or computers that pass something on. It needs at least three copies:

```qedo title="table.qed"
model "Friends at a table"

const Names = {ana, ben, zoe}

actor Kid in Names:
    var cookies: 0..2 = 0

    action Eat:
        when cookies < 2
        cookies += 1

done when all k in Kid: k.cookies == 2

expect "Ben can eat first": possible Kid[ben].cookies == 1

view:
    Kid as ring
```

![Three boxes in a circle, one for each kid](/img/views/table.svg)

### Arrows: `as edges` {#edges}

For [a map](language/types.md#map) that says who belongs to whom. An arrow goes from each key to its value:

```qedo title="likes.qed"
model "Who likes whom?"

const Names = {ana, ben, zoe}

var likes: map Names to Names or none = {ana: ben, ben: none, zoe: none}

action Meet:
    when likes[ben] == none
    likes[ben] = zoe

done when likes[ben] == zoe

expect "Ben likes somebody": possible likes[ben] != none

view:
    likes as edges
```

![Arrows from Ana to Ben and from Ben to Zoe](/img/views/likes.svg)

- `none` gets no arrow. If the value is a set or a list, there is one arrow for each thing in it.
- `likes as edges from value to key` turns the arrows round.
- A map with more than 16 keys is drawn without arrows.

### Rows and columns: `as grid` {#grid}

For a board, a map of a room or a table. The value is a map of maps, a list of lists, or a map from pairs `(row, column)`:

```qedo title="board.qed"
model "A small board"

type Mark = x | o

var board: map 1..3 to map 1..3 to Mark or none = map r in 1..3: map c in 1..3: none

action Start:
    when board[2][2] == none
    board[2][2] = x

done when board[2][2] == x

expect "x can take the middle": possible board[2][2] == x

view:
    board as grid
```

![A board with three rows and three columns, and an x in the middle](/img/views/board.svg)

A field with `none` stays empty. There is room for 16 rows and 16 columns.

## Groups {#groups}

If a model has a hundred states, nobody can read the drawing of all of them. `group` puts those with the same value together. Studio shows the groups, and you open the one that you want to see:

```qedo
type Light = red | green

var light: Light = red
var jar: 0..3 = 3

actor Kid count 2:
    var happy: bool = false

view:
    group ByLight = light
    group ByBoth = (light, jar)
    group Nested = light, jar
    group FirstKid = Kid[1]
```

| Line                          | What is together                                               |
| ----------------------------- | -------------------------------------------------------------- |
| `group ByLight = light`       | all states with a red light, and all with a green one          |
| `group ByBoth = (light, jar)` | all states with the same light and the same number             |
| `group Nested = light, jar`   | first by the light, and inside of each group by the number     |
| `group FirstKid = Kid[1]`     | all states in which everything about the first kid is the same |

Each group needs a name of its own. Studio begins with the first group. Choose another one, or the single states, under **Group by**. [The Studio guide](generated/studio-guide.md#grouping-by-value) shows how.

## Saved layouts {#saved-layouts}

If you move the states in Studio and press **Save layout**, Studio writes a line such as `graph as positions {…}` into the model. It holds the places, so that the picture looks the same next time. You never need to write this line yourself. If the places no longer fit after a change to the model, [the Studio guide](generated/studio-guide.md#saving-graph-positions) shows how to begin again.

## Rules that change little or nothing {#rules-that-change-little-or-nothing}

`as table`, `as list`, `as queue` and `as card` are the names of the shapes that maps, lists, channels and actors have anyway. `as number` turns a list, a set or a tuple into plain text.

## All of it in one model {#example}

```qedo
model "Cars at a light"

type Colour = red | yellow | green

var light: Colour = red
var cars: 0..3 = 0

action Arrive (unfair):
    when cars < 3
    cars += 1

action Go:
    when light == red
    light = green

action Pass:
    when light == green and cars > 0
    cars -= 1

action Slow:
    when light == green
    light = yellow

action Stop:
    when light == yellow
    light = red

expect "the road can clear": always possible cars == 0
expect "the road can fill": possible cars == 3

view:
    light as state colours {red: "#d33", yellow: "#eb0", green: "#2a2"}
    cars as bar
    Arrive as transition {colour: "slate"}
    state when light == red and cars == 3 as colour "orange"
    show room = 3 - cars
    group ByLight = light
    group ByLightThenCars = light, cars
```
