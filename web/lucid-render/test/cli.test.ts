import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, vi } from "vitest";
import { main, USAGE } from "../src/cli";
import { loadDocument, RenderError, toPng, toSvg } from "../src/index";

const fixtures = join(import.meta.dirname, "../../lucid-react/test/fixtures");
const fx = (name: string) => join(fixtures, `${name}.json`);
const tmp = mkdtempSync(join(tmpdir(), "lucid-render-"));

/**
 * A stand-in for the `lucid` command: prints a fixture for `check --json`,
 * with an exit status and stderr chosen by the model file's name.
 */
function fakeLucid(): string {
  const path = join(tmp, "fake-lucid.mjs");
  writeFileSync(
    path,
    `#!/usr/bin/env node
import { readFileSync, writeSync } from "node:fs";
const [cmd, flag, model] = process.argv.slice(2);
if (cmd !== "check" || flag !== "--json") { console.error("bad args"); process.exit(2); }
const name = model.split("/").pop().replace(/\\.lucid$/, "");
if (name === "crash") { console.error("boom"); process.exit(101); }
if (name === "garbage") { process.stdout.write("not json"); process.exit(0); }
const doc = readFileSync(${JSON.stringify(fixtures)} + "/" + (name.split("-")[1] ?? "crossing") + ".json", "utf8");
const exit = /^exit(\\d)-/.exec(name);
if (exit) { process.stdout.write(doc); process.exit(Number(exit[1])); }
if (name.startsWith("blank-")) { process.stdout.write("  \\n"); process.exit(1); }
if (name.startsWith("killed-")) { writeSync(1, doc); process.kill(process.pid, "SIGKILL"); }
if (name.startsWith("big-")) { writeSync(1, doc + " ".repeat(3 * 1024 * 1024)); process.exit(0); }
process.stdout.write(readFileSync(${JSON.stringify(fixtures)} + "/" + name + ".json", "utf8"));
process.exit(name === "errors_types" ? 2 : name === "transfer" ? 1 : 0);
`,
  );
  chmodSync(path, 0o755);
  return path;
}
const lucid = fakeLucid();

function io() {
  const out = { stdout: "", stderr: "" };
  return { out, io: { stdout: (s: string) => (out.stdout += s), stderr: (s: string) => (out.stderr += s) } };
}

async function run(...args: string[]) {
  const { out, io: sink } = io();
  const code = await main(args, sink);
  return { code, ...out };
}

const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

function pngSize(buf: Buffer): [number, number] {
  expect(buf.subarray(0, 8).equals(PNG)).toBe(true);
  return [buf.readUInt32BE(16), buf.readUInt32BE(20)];
}

afterAll(() => {
  vi.restoreAllMocks();
});

describe("lucid-render", () => {
  it("prints help", async () => {
    const r = await run("--help");
    expect(r.code).toBe(0);
    expect(r.stdout).toBe(`${USAGE}\n`);
  });

  it("rejects bad usage", async () => {
    expect((await run()).code).toBe(2);
    expect((await run("a", "b")).stderr).toContain("usage: lucid-render");
    const bad = await run("--nope", "x.json");
    expect(bad.code).toBe(2);
    expect(bad.stderr).toMatch(/Unknown option '--nope'/);
    const view = await run(fx("crossing"), "--view", "pie");
    expect(view).toMatchObject({ code: 2, stderr: 'unknown view "pie"; use one of model, state, timeline, sequence, graph\n' });
    const format = await run(fx("crossing"), "--all", "--format", "gif");
    expect(format).toMatchObject({ code: 2, stderr: '--format is svg or png, not "gif"\n' });
  });

  it("writes SVG to stdout", async () => {
    const r = await run(fx("crossing"));
    expect(r.code).toBe(0);
    expect(r.stdout).toMatch(/^<\?xml[^]*<title>Model: Crossing<\/title>[^]*<\/svg>\n$/);
  });

  it("writes SVG and PNG files", async () => {
    const svgFile = join(tmp, "t.svg");
    expect((await run(fx("transfer"), "--view", "timeline", "-o", svgFile)).code).toBe(0);
    const svg = readFileSync(svgFile, "utf8");
    expect(svg).toContain("money is conserved");
    const pngFile = join(tmp, "t.PNG");
    expect((await run(fx("transfer"), "--view", "timeline", "--out", pngFile, "--scale", "1")).code).toBe(0);
    const [w, h] = pngSize(readFileSync(pngFile));
    const [, sw, sh] = /width="(\d+)" height="(\d+)"/.exec(svg)!;
    expect([w, h]).toEqual([Number(sw), Number(sh)]);
    const big = join(tmp, "t2.png");
    expect((await run(fx("transfer"), "--view", "timeline", "-o", big)).code).toBe(0);
    expect(pngSize(readFileSync(big))).toEqual([w * 2, h * 2]);
  });

  it("passes the property, step and model through", async () => {
    const r = await run(fx("request_reply"), "--view", "state", "--property", "both are served", "--step", "2");
    expect(r.stdout).toContain("holds; reached in 6 steps: after step 2,");
    const sweep = await run(fx("sweep_int"), "--model", "1");
    expect(sweep.code).toBe(0);
    expect(sweep.stdout).not.toBe((await run(fx("sweep_int"))).stdout);
  });

  it("reports what it cannot draw", async () => {
    const r = await run(fx("peterson"), "--view", "timeline");
    expect(r).toMatchObject({ code: 1, stderr: "lucid-render: the timeline needs a trace, and no result has one (every property holds)\n" });
    expect((await run(fx("crossing"), "--step", "x")).stderr).toBe('lucid-render: --step takes a whole number, not "x"\n');
    expect((await run(fx("crossing"), "--step", "1.5")).code).toBe(1);
    expect((await run(fx("crossing"), "--model", "x")).stderr).toBe('lucid-render: --model takes a whole number, not "x"\n');
    expect((await run(fx("crossing"), "--view", "state", "--step", "0")).code).toBe(0);
    expect((await run(fx("crossing"), "--model=-1")).stderr).toBe('lucid-render: --model takes a whole number, not "-1"\n');
    expect((await run(fx("crossing"), "-o", join(tmp, "x.png"), "--scale", "0")).stderr).toBe("lucid-render: scale must be between 0 and 16, not 0\n");
    expect((await run(join(tmp, "missing.json"))).stderr).toBe(`lucid-render: cannot read ${join(tmp, "missing.json")}: ENOENT\n`);
  });

  it("draws every view with --all and skips the ones that do not apply", async () => {
    const dir = join(tmp, "all");
    const r = await run(fx("crossing"), "--all", "--out-dir", dir, "--format", "png");
    expect(r.code).toBe(0);
    const files = r.stdout.trim().split("\n");
    expect(files.map((f) => f.slice(dir.length + 1))).toEqual([
      "crossing-model.png",
      "crossing-state.png",
      "crossing-timeline.png",
      "crossing-sequence.png",
      "crossing-graph.png",
    ]);
    for (const f of files) pngSize(readFileSync(f));
    const quiet = await run(fx("chang_roberts"), "--all", "--out-dir", dir);
    expect(quiet.code).toBe(0);
    expect(quiet.stdout.trim().split("\n")).toEqual([join(dir, "chang_roberts-model.svg")]);
    expect(readFileSync(join(dir, "chang_roberts-model.svg"), "utf8")).toMatch(/^<\?xml/);
    expect(quiet.stderr).toContain("skipped state: the state view needs a trace");
    expect(quiet.stderr).toContain("skipped graph: the state graph is drawn only for small models");
    const none = await run(fx("errors_types"), "--all", "--out-dir", dir);
    expect(none.code).toBe(1);
    expect(none.stdout).toBe("");
  });

  it("writes --all into the current folder by default", async () => {
    const cwd = vi.spyOn(process, "cwd").mockReturnValue(tmp);
    try {
      expect((await run(fx("die_hard"), "--all")).code).toBe(0);
      expect(existsSync(join(tmp, "die_hard-model.svg"))).toBe(true);
    } finally {
      cwd.mockRestore();
    }
  });

  it("checks .lucid models with the lucid command", async () => {
    const r = await run(join(tmp, "transfer.lucid"), "--lucid", lucid, "--view", "sequence");
    expect(r.code).toBe(0);
    expect(r.stdout).toContain("money is conserved");
    const errors = await run(join(tmp, "errors_types.lucid"), "--lucid", lucid);
    expect(errors.code).toBe(1);
    expect(errors.stderr).toMatch(/^lucid-render: the model has errors:\n/);
    const crash = await run(join(tmp, "crash.lucid"), "--lucid", lucid);
    expect(crash.stderr).toBe(`lucid-render: ${lucid} check --json ${join(tmp, "crash.lucid")} failed: boom\n`);
    const garbage = await run(join(tmp, "garbage.lucid"), "--lucid", lucid);
    expect(garbage.stderr).toMatch(/is not Lucid View JSON: /);
    const missing = await run(join(tmp, "x.lucid"), "--lucid", join(tmp, "no-such-lucid"));
    expect(missing.stderr).toBe(`lucid-render: cannot run "${join(tmp, "no-such-lucid")}": install the Lucid checker or pass --lucid <path>\n`);
  });

  it("accepts only clean output from the lucid command", async () => {
    const fail = (name: string) => loadDocument(join(tmp, `${name}.lucid`), { lucid });
    await expect(fail("exit4-crossing")).rejects.toThrow(RenderError);
    // 3: a limit cut the check short, which the document says itself.
    expect((await fail("exit3-crossing")).models[0].name).toBe("Crossing");
    await expect(fail("blank-crossing")).rejects.toThrow(/failed/);
    await expect(fail("killed-crossing")).rejects.toThrow(/failed/);
    expect((await fail("big-crossing")).models[0].name).toBe("Crossing");
  });

  it("finds the lucid command on the PATH", async () => {
    const bin = join(tmp, "bin");
    mkdirSync(bin, { recursive: true });
    copyFileSync(lucid, join(bin, "lucid"));
    chmodSync(join(bin, "lucid"), 0o755);
    const before = { path: process.env.PATH, lucid: process.env.LUCID };
    process.env.PATH = `${bin}:${before.path}`;
    delete process.env.LUCID;
    try {
      expect((await loadDocument(join(tmp, "crossing.lucid"))).models[0].name).toBe("Crossing");
    } finally {
      process.env.PATH = before.path;
      if (before.lucid !== undefined) process.env.LUCID = before.lucid;
    }
  });

  it("finds the lucid command in $LUCID", async () => {
    const before = process.env.LUCID;
    process.env.LUCID = lucid;
    try {
      const doc = await loadDocument(join(tmp, "crossing.lucid"));
      expect(doc.models[0].name).toBe("Crossing");
    } finally {
      if (before === undefined) delete process.env.LUCID;
      else process.env.LUCID = before;
    }
  });
});

describe("unexpected failures", () => {
  it("are not hidden", async () => {
    const broken = join(tmp, "broken.json");
    writeFileSync(broken, JSON.stringify({ version: 1, models: [{}] }));
    await expect(run(broken)).rejects.toThrow(TypeError);
    await expect(run(broken, "--all", "--out-dir", join(tmp, "b"))).rejects.toThrow(TypeError);
    await expect(run(fx("crossing"), "-o", tmp)).rejects.toThrow(/EISDIR/);
  });

  it("writes to the real stdout and stderr by default", async () => {
    const out = vi.spyOn(process.stdout, "write").mockImplementation(() => true);
    const err = vi.spyOn(process.stderr, "write").mockImplementation(() => true);
    expect(await main(["--help"])).toBe(0);
    expect(await main([])).toBe(2);
    expect(out).toHaveBeenCalledWith(`${USAGE}\n`);
    expect(err).toHaveBeenCalledWith(`${USAGE}\n`);
  });
});

describe("library", () => {
  it("rejects documents that are not Lucid View JSON", async () => {
    const wrong = join(tmp, "wrong.json");
    writeFileSync(wrong, JSON.stringify({ version: 2, models: [] }));
    await expect(loadDocument(wrong)).rejects.toThrow(`${wrong} is not Lucid View JSON version 1`);
    writeFileSync(wrong, "null");
    await expect(loadDocument(wrong)).rejects.toThrow(RenderError);
    writeFileSync(wrong, JSON.stringify({ version: 1, models: {} }));
    await expect(loadDocument(wrong)).rejects.toThrow(RenderError);
  });

  it("renders SVG and rasterises it with extra fonts", async () => {
    const doc = await loadDocument(fx("die_hard"));
    const svg = toSvg(doc, { view: "state" });
    const [w, h] = pngSize(toPng(svg, { scale: 0.5, fonts: [] }));
    expect(w).toBeGreaterThan(50);
    expect(h).toBeGreaterThan(20);
    expect(() => toPng(svg, { scale: 17 })).toThrow(RenderError);
    const tiny = '<svg xmlns="http://www.w3.org/2000/svg" width="2" height="1"></svg>';
    expect(pngSize(toPng(tiny, { scale: 16 }))).toEqual([32, 16]);
    expect(() => toPng(svg, { scale: Number.NaN })).toThrow(RenderError);
  });
});

describe("fonts", () => {
  const dir = "/usr/share/fonts/truetype/liberation";
  const fonts = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".ttf")).slice(0, 2) : [];
  it.skipIf(fonts.length < 2)("takes several --font files", async () => {
    const out = join(tmp, "fonts.png");
    const args = fonts.flatMap((f) => ["--font", join(dir, f)]);
    expect((await run(fx("crossing"), ...args, "-o", out)).code).toBe(0);
    pngSize(readFileSync(out));
  });
});
