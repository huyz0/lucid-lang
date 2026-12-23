/** Colours shared by every view. */
export const theme = {
  background: "#ffffff",
  ink: "#1f2328",
  muted: "#656d76",
  faint: "#8c959f",
  line: "#d0d7de",
  panel: "#f6f8fa",
  card: "#ffffff",
  accent: "#0969da",
  accentSoft: "#ddf4ff",
  changed: "#fff1b8",
  changedLine: "#d4a72c",
  pass: "#1a7f37",
  passSoft: "#dafbe1",
  fail: "#cf222e",
  failSoft: "#ffebe9",
  unknown: "#9a6700",
  unknownSoft: "#fff8c5",
  shade: "#eef1f4",
};

/** The colour names of `view` blocks, as in Studio. */
const NAMED: Record<string, string> = {
  slate: "#656d76",
  blue: "#0969da",
  mint: "#3a9d7c",
  green: "#1a7f37",
  amber: "#e0a30c",
  yellow: "#eac54f",
  orange: "#d9661f",
  red: "#cf222e",
};

/** The hex colour that a `view` block asks for, or null if it is not one. */
export function colourOf(name: string): string | null {
  if (/^#([\da-f]{3}|[\da-f]{6})$/i.test(name)) {
    return name;
  }
  return Object.hasOwn(NAMED, name) ? NAMED[name] : null;
}

/** Colours for enum chips without a `view` colour, picked by name. */
const PALETTE = [
  "#0969da",
  "#1a7f37",
  "#bf3989",
  "#9a6700",
  "#8250df",
  "#bc4c00",
  "#0a7d8c",
  "#6e7781",
];

/**
 * The colour of an enum value: by its position in its type (`{idle, busy}`)
 * when the type is known, so the values of one type never share a colour;
 * else by a hash of the name.
 */
export function colourFor(name: string, type: string | null = null): string {
  const members = type !== null && /^\{.*\}$/.test(type) ? type.slice(1, -1).split(",").map((m) => m.trim()) : [];
  const at = members.indexOf(name);
  if (at >= 0) {
    return PALETTE[at % PALETTE.length];
  }
  let h = 0;
  for (const ch of name) {
    h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  }
  return PALETTE[h % PALETTE.length];
}

/** Black or white text, whichever reads better on `background` (#rgb or #rrggbb). */
export function textOn(background: string): string {
  let hex = background.replace("#", "");
  if (hex.length === 3) {
    hex = [...hex].map((c) => c + c).join("");
  }
  const n = parseInt(hex, 16);
  if (hex.length !== 6 || Number.isNaN(n)) {
    return "#ffffff";
  }
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  return 0.299 * r + 0.587 * g + 0.114 * b > 150 ? "#1f2328" : "#ffffff";
}
