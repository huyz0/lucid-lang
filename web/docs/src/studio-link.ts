/** The part of Studio's address that opens a model, or null for a fragment. */
export function studioHash(source: string, title?: string): string | null {
  if (!/^model "/m.test(source)) return null;
  // Studio has the built-in patterns, but not the other files of a folder.
  if (/^(?:refines|use) "(?!patterns\/)/m.test(source)) return null;
  const name = title?.replace(/\.qed$/, "") ?? /^model "([^"]+)"/m.exec(source)?.[1] ?? "model";
  return "#" + new URLSearchParams({ name, source: source.trimEnd() }).toString();
}
