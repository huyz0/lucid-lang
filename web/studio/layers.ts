// Reuse the two inner surfaces at arbitrary nesting depths.
export function layer(depth: number) {
  return depth === 0 ? 1 : depth % 2 ? 2 : 3;
}
