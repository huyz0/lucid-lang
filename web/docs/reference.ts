// The reference pages that are written for this site, and what they explain.
// test-reference.ts runs their examples and compares this list with the source.

/** Pages in docs/ whose every example is tested by itself. */
export const reference = ["language/types.md"];

/** Every kind of type, and the section that explains it. */
export const elements: Record<string, string> = {
  bool: "language/types#bool",
  "0..10": "language/types#range",
  int: "language/types#int",
  "red | green": "language/types#enum",
  "Data(n: 0..3) | Ping": "language/types#union",
  "{ owner: Names }": "language/types#record",
  "(T, U)": "language/types#tuple",
  "set of": "language/types#set",
  "list of": "language/types#list",
  "map K to V": "language/types#map",
  "or none": "language/types#optional",
  "an actor": "language/types#actor",
  "another name": "language/types#alias",
  "a constant set": "language/types#constant-set",
};
