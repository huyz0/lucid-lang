import { atIndex } from "./guards.ts";

export interface Change {
  from: number;
  to: number;
  insert: string;
}

/** How many pairs of lines are compared at most. */
const MOST = 1_000_000;

/** The one change between two texts that leaves out what they share. */
export function difference(old: string, text: string, at = 0): Change {
  let from = 0,
    end = old.length,
    to = text.length;
  while (from < end && old[from] === text[from]) from++;
  while (end > from && to > from && old[end - 1] === text[to - 1]) {
    end--;
    to--;
  }
  return { from: at + from, to: at + end, insert: text.slice(from, to) };
}

/**
 * The lines of two texts that are the same, as pairs of line numbers from 0.
 * The last pair is the end of both.
 */
function shared(old: string[], text: string[]): [number, number][] {
  const pairs: [number, number][] = [];
  let first = 0,
    end = old.length,
    to = text.length;
  while (first < end && first < to && old[first] === text[first]) {
    pairs.push([first, first]);
    first++;
  }
  while (end > first && to > first && old[end - 1] === text[to - 1]) {
    end--;
    to--;
  }
  const height = end - first,
    width = to - first + 1;
  if (height * width <= MOST) {
    // The longest list of lines in common, counted from each pair to the end.
    const most = new Uint32Array((height + 1) * width);
    const count = (i: number, j: number) =>
      atIndex(most, (i - first) * width + j - first);
    for (let i = end - 1; i >= first; i--)
      for (let j = to - 1; j >= first; j--)
        most[(i - first) * width + j - first] =
          old[i] === text[j]
            ? count(i + 1, j + 1) + 1
            : Math.max(count(i + 1, j), count(i, j + 1));
    let i = first,
      j = first;
    while (i < end && j < to) {
      if (old[i] === text[j]) pairs.push([i++, j++]);
      else if (count(i + 1, j) >= count(i, j + 1)) i++;
      else j++;
    }
  }
  for (; end <= old.length; end++, to++) pairs.push([end, to]);
  return pairs;
}

/**
 * The changes from one text to another, line by line. Lines that stay are
 * left alone, so that breakpoints stay with them.
 */
export function lineChanges(old: string, text: string): Change[] {
  const before = old.split("\n"),
    after = text.split("\n");
  const starts = [0];
  for (const line of before)
    starts.push(atIndex(starts, starts.length - 1) + line.length + 1);
  const changes: Change[] = [];
  let i = 0,
    j = 0;
  for (const [same, next] of shared(before, after)) {
    for (; i < same && j < next; i++, j++)
      changes.push(
        difference(atIndex(before, i), atIndex(after, j), atIndex(starts, i)),
      );
    const at = atIndex(starts, i);
    const lines = after.slice(j, next).join("\n");
    // The last line has no line break after it, only one before it.
    if (j < next)
      changes.push(
        i < before.length
          ? { from: at, to: at, insert: lines + "\n" }
          : { from: old.length, to: old.length, insert: "\n" + lines },
      );
    else if (i < same) {
      const last = same === before.length ? 1 : 0;
      changes.push({
        from: at - last,
        to: atIndex(starts, same) - last,
        insert: "",
      });
    }
    i = same + 1;
    j = next + 1;
  }
  return changes;
}
