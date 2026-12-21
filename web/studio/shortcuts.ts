export const mac = /Mac|iPhone|iPad/.test(navigator.userAgent);
export const keys = (text: string) =>
  mac
    ? text
        .replaceAll("Ctrl", "⌘")
        .replaceAll("Alt", "⌥")
        .replaceAll("Shift", "⇧")
    : text;
export const renameKeys = mac ? "F2 / ⌃⌘R" : "F2";
export function renameKey(e: KeyboardEvent) {
  return (
    e.key === "F2" ||
    (mac &&
      e.metaKey &&
      e.ctrlKey &&
      !e.altKey &&
      !e.shiftKey &&
      e.code === "KeyR")
  );
}
