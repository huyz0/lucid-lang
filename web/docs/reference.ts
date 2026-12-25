// The reference pages that are written for this site, and what they explain.
// test-reference.ts runs their examples and checks these lists.

/** Pages in docs/ whose every example is tested by itself. */
export const reference = ["language/types.md"];

/** Where each row of a table in the language reference of the agent skill is
 * explained. A new row there needs an entry here, and a section on the site. */
export const elements: Record<string, Record<string, string>> = {
  "Types and values": {
    "`bool`": "language/types#bool",
    "`0..10`, `-5..5`, `0..N`": "language/types#range",
    "`int`": "language/types#int",
    "`type Colour = red | green`": "language/types#enum",
    "`type Msg = Data(n: 0..3) | Ping`": "language/types#union",
    "`type Acct = { owner: Names, money: 0..9 }`": "language/types#record",
    "`type Small = 0..3`": "language/types#alias",
    "`(T, U)`": "language/types#tuple",
    "`set of T`": "language/types#set",
    "`list of T max N`": "language/types#list",
    "`map K to V`": "language/types#map",
    "`T or none`": "language/types#optional",
    "an actor name, `A`": "language/types#actor",
  },
};

/** The first column of tables that have only words in them, and nothing to run. */
export const words = ["Word", "You may look for"];

/** Names for the tables with the columns Type and A value. */
export const names = `
type Flavour = vanilla | lemon
actor Kid count 2
`;
