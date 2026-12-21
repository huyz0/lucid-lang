import { replay } from "../src/index";

it("preserves the sequence of segments even with multiple awaits", async () => {
  const seen: number[] = [];
  const log = await replay("2,1,1,2,1,2", t => async id => {
    for (let i = 0; i < 2; i++) {
      seen.push(id);
      await t.checkpoint(id);
    }
    seen.push(id);
    t.step("commit").actor("Worker", id).emit();
    return true;
  });
  expect(seen).toEqual([2, 1, 1, 2, 1, 2]);
  expect(log).toContain('"run":"2,1,1,2,1,2"');
});

it("rejects invalid orders, divergence and refused actions", async () => {
  for (const token of ["", "0", "2", "2,2", "bad", "1,", "1,".repeat(256) + "1"]) {
    await expect(replay(token, () => () => true)).rejects.toThrow("invalid schedule");
  }
  await expect(replay("1,1", () => () => true)).rejects.toThrow("diverged");
  await expect(replay("1", () => () => false)).rejects.toThrow("refused");
  await expect(replay("1", t => async id => { await t.checkpoint(id); return true; })).rejects.toThrow("diverged");
});

it("reports an invalid checkpoint or a stalled actor", async () => {
  await expect(replay("1", t => async () => { await t.checkpoint(-1); return true; })).rejects.toThrow("invalid checkpoint");
  vi.useFakeTimers();
  try {
    const check = expect(replay("1", () => () => new Promise<boolean>(() => {}))).rejects.toThrow("timed out");
    await vi.advanceTimersByTimeAsync(10_000);
    await check;
  } finally {
    vi.useRealTimers();
  }
});
