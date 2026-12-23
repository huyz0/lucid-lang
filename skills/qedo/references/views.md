# Qedo views

A `view:` block says how to draw a model: its colours, shapes, extra values and groups of states. It never changes the steps or the results of a check. A model without one is drawn with default colours, so add a view only to make a picture easier to read. The model at the end uses most forms and passes `qedo check`.

```
view:
    light as state colours {red: "#d33", yellow: "#eb0", green: "#2a2"}
    cars, waiting as bar
    state when light == green and cars > 0 as colour "blue"
    group ByLight = light
```

There is one rule per line, and a rule can name several variables. If two rules give one name a shape, or two give it colours, the last one counts. The rules work in two places: [Studio](https://github.com/huyz0/qedo/blob/main/web/studio/README.md#appearance) and the drawings that `qedo-render` [saves as SVG or PNG](checking.md#json-and-pictures). A drawing of a state needs a rule that prints a run, such as a failed rule or a `possible` one.

| Rule | Effect | Studio | Drawings |
| --- | --- | --- | --- |
| `light as state colours {red: "#d33"}` | colours the values of one variable | yes | yes |
| `light as chip colours {red: "#d33"}` | the same, and it also colours numbers in drawings | yes | yes |
| `Colour as colours {red: "red"}` | colours the values of an enum type | yes | yes |
| `Go as transition {colour: "blue"}` | colours the arrows of an action | yes | no |
| `state when P as colour "red"` | colours the whole state where P is true | yes | yes |
| `show total = alice + bob` | adds a value worked out from the state, in the state and in each step of a run | yes | yes |
| `group ByLight = light` | groups the states of the state graph | yes | no |
| `cars as bar` | draws a number in a range as a bar | no | yes |
| `cars as chip` | draws a number as a coloured label | no | yes |
| `Phil as ring` | puts the copies of an actor in a circle, from three copies on | no | yes |
| `holder as edges` | draws a map as arrows from its keys to its values | no | yes |
| `board as grid` | draws rows and columns | no | yes |
| `graph as positions {…}` | keeps the layout that you saved in Studio | yes | no |

## Colours

- Write one of the names slate, blue, mint, green, amber, yellow, orange and red, or a hex colour such as `"#d33"` or `"#dd3333"`. Another name gives the default colour.
- A colour map can use the values of an enum, `true` and `false`, or numbers: `walking as state colours {true: "#36c"}`. For numbers in a drawing, write `chip colours`.
- The colours of a variable win over those of its type, value by value.
- For a variable of an actor, name the actor: `Client.phase as state colours {idle: "#888"}`. For its action, write `Client.Ask as transition {colour: "blue"}`.
- `state when` takes a condition about one state. It must be true or false; the checker does not report another kind of value. If several match, the last one wins. It also wins over the colours of variables and types.

## Shapes and extra values

- `show name = expression` takes an expression about one state, like `state when`. To show `enabled(Go)`, put it in a `def` first. A state where the expression has no value, for example because it divides by zero, leaves it out, so a value that never appears has a mistake in it. The name must not be a variable. It can have a rule of its own, such as `total as chip`, but not `bar`, which needs a variable with a range.
- `edges` can end with `from key to value` or `from value to key` for the direction of the arrows. A value that is a set or list gets one arrow for each item, and `none` gets no arrow.
- `grid` takes a list or map whose values are lists or maps, such as `map 1..3 to map 1..3 to Mark`, or a map from pairs `(row, column)`. `none` is an empty cell.
- A map with more than 16 keys has no arrows, and a grid has at most 16 rows and 16 columns. A larger value keeps its usual drawing.

## Groups

`group Name = expression` puts the states with the same value in one group, so a large state graph can be read. Studio opens with the first group, unless another one has a saved layout, and lists all of them under **Group by**.

```
view:
    group ByLight = light                # one group per colour
    group ByBoth = (light, cars)         # one group per pair
    group Nested = light, cars           # by light, then by cars inside each
    group FirstClient = Client[1]        # everything that one copy stores
```

Commas add levels. Parentheses make one value. Each group needs its own name. [Grouping by value](https://github.com/huyz0/qedo/blob/main/web/studio/README.md#grouping-by-value) shows how to use groups in Studio.

## Saved layouts

`graph as positions {…}` holds the places of the nodes that you move in Studio. **Save layout** writes it, so you never need to write it yourself. See [Saving graph positions](https://github.com/huyz0/qedo/blob/main/web/studio/README.md#saving-graph-positions).

## Rules that change little or nothing

The widgets `table`, `list`, `queue` and `card` name the drawings that maps, lists, channels and actors have without a rule. `number` only turns a list, set or tuple into plain text.

The checker reports an unknown name in `state when`, `group` and `show`. It does not report one in the other rules, so check the spelling if a rule does nothing.

## Example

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
