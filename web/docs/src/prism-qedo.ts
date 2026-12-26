import { Prism } from "prism-react-renderer";

// The same words that Studio's editor colours.
Prism.languages.qedo = {
  annotation: /@[A-Za-z_]\w*/,
  comment: /#.*/,
  string: /"(?:\\.|[^"\\\n])*"?/,
  // Only at the start of a line: elsewhere it can be a name.
  "fair-line": {
    pattern: /^(?:strongly[ \t]+)?fair(?=\s*:|\s+for\b)/m,
    alias: "keyword",
  },
  keyword:
    /\b(?:model|type|var|action|actor|expect|when|then|process|view|done|channel|const|on|monitor|scenario|refines|use|with|is|where|means|check|assume|def|count|as|show|if|elif|else|choose|pick|match|case|loop|send|receive|return|let|for|each|in|from)\b/,
  logic:
    /\b(?:possible|eventually|always|never|until|leads|and|or|not|all|some|is|true|false|none)\b/,
  "class-name": /\b[A-Z]\w*/,
  number: /\b\d+\b/,
  operator: /[=+\-<>!|]+/,
};
