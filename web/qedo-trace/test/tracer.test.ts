import { Tracer, sinks, toJson } from "../src/index";

describe("toJson", () => {
  it("converts values from code", () => {
    expect(toJson(undefined)).toBeNull();
    expect(toJson(null)).toBeNull();
    expect(toJson(true)).toBe(true);
    expect(toJson(3)).toBe(3);
    expect(toJson("a")).toBe("a");
    expect(toJson(5n)).toBe(5);
    expect(toJson(() => 1)).toBeNull();
    expect(toJson(Symbol("s"))).toBeNull();
    expect(toJson([1, new Set([2, 3])])).toEqual([1, [2, 3]]);
    expect(toJson(new Map<unknown, unknown>([["a", 1], [2, true], [[1, 2], null]]))).toEqual({ a: 1, "2": true, "[1,2]": null });
    expect(toJson({ x: 1, y: undefined, z: { w: new Set(["q"]) } })).toEqual({ x: 1, y: null, z: { w: ["q"] } });
    expect(toJson({ toJSON: () => new Set([1]) })).toEqual([1]);
  });
});

describe("Tracer", () => {
  it("builds events in order", () => {
    const log = sinks.memory();
    const t = new Tracer(log, { run: "r1" });
    t.init().set("x", 0).emit();
    t.step("go").actor("Server").set("x", 1).set("x", 2).emit();
    t.step("transfer").actor("Teller", 1).emit();
    t.step("on Ping").actor("Node", "ana").set("seen", new Set([2, 1])).emit();
    t.end().set("x", 2).emit();
    expect(log.events).toEqual([
      { init: true, state: { x: 0 }, run: "r1", seq: 0 },
      { step: "go", actor: "Server", state: { x: 2 }, run: "r1", seq: 1 },
      { step: "transfer", actor: "Teller", id: 1, run: "r1", seq: 2 },
      { step: "on Ping", actor: "Node", id: "ana", state: { seen: [2, 1] }, run: "r1", seq: 3 },
      { end: true, state: { x: 2 }, run: "r1", seq: 4 },
    ]);
    expect(log.lines().split("\n")[1]).toBe('{"qedo":{"step":"go","actor":"Server","state":{"x":2},"run":"r1","seq":1}}');
    expect(new Tracer(() => {}).step("a").toJSON()).toEqual({ step: "a", seq: 0 });
  });

  it("writes through every sink", () => {
    const lines: string[] = [];
    new Tracer(sinks.jsonLines((l) => lines.push(l))).step("a").emit();
    expect(lines).toEqual(['{"qedo":{"step":"a","seq":0}}\n']);

    const pinoCalls: unknown[][] = [];
    new Tracer(sinks.pino({ info: (...a: unknown[]) => pinoCalls.push(a) })).step("b").emit();
    expect(pinoCalls).toEqual([[{ qedo: { step: "b", seq: 0 } }, "qedo step"]]);

    const winstonCalls: unknown[][] = [];
    new Tracer(sinks.winston({ info: (...a: unknown[]) => winstonCalls.push(a) })).step("c").emit();
    expect(winstonCalls).toEqual([["qedo step", { qedo: { step: "c", seq: 0 } }]]);

    const out: string[] = [];
    new Tracer(sinks.consoleJson((l) => out.push(l))).step("d").emit();
    expect(out).toEqual(['{"msg":"qedo step","qedo":{"step":"d","seq":0}}']);
    const spy = vi.spyOn(console, "log").mockImplementation(() => {});
    new Tracer(sinks.consoleJson()).step("e").emit();
    expect(spy).toHaveBeenCalledWith('{"msg":"qedo step","qedo":{"step":"e","seq":0}}');
    spy.mockRestore();

    const spanEvents: unknown[][] = [];
    const span = { addEvent: (...a: unknown[]) => spanEvents.push(a) };
    new Tracer(sinks.otel(() => span)).step("f").emit();
    new Tracer(sinks.otel(() => undefined)).step("g").emit();
    expect(spanEvents).toEqual([["qedo step", { qedo: '{"step":"f","seq":0}' }]]);
  });
});
