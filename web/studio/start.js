// npm start. Plain JavaScript, because an older Node.js cannot read local.ts.
const [major, minor] = process.versions.node.split(".").map(Number);
if (major < 24 || (major === 24 && minor < 14)) {
  console.error(
    "Studio needs Node.js 24.14 or later. This is " + process.version + ".",
  );
  process.exitCode = 1;
} else await import("./local.ts");
