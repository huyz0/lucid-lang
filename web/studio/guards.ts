// Use only for invariants established by the caller (e.g. a mounted template).
// Optional controls and incomplete source are handled at their use sites.
export function required<T>(
  value: T | null | undefined,
  description: string,
): T {
  if (value == null) throw new Error("Missing " + description);
  return value;
}

// A loop bound or a checker-provided index can be invalidated by stale data.
export function atIndex<T>(items: ArrayLike<T>, index: number): NonNullable<T> {
  const item = items[index];
  if (item == null)
    throw new RangeError(
      "Missing item " + index + " in collection of length " + items.length,
    );
  return item;
}

export function elementOf<E extends Element>(
  value: EventTarget | null | undefined,
  kind: { new (): E },
): E {
  if (!(value instanceof kind)) throw new Error("Expected a " + kind.name);
  return value;
}

export function formValue(el: HTMLElement): string {
  if (
    el instanceof HTMLInputElement ||
    el instanceof HTMLSelectElement ||
    el instanceof HTMLTextAreaElement
  )
    return el.value.trim();
  throw new Error("Expected a form field for " + el.id);
}

export function hasKey<T extends object>(
  object: T,
  key: string,
): key is keyof T & string {
  return Object.hasOwn(object, key);
}
