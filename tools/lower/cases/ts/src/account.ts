import check, { clamp, enough, LIMIT, OnlyRule, Rule, StrictRule } from "./limits";
import * as limits from "./limits";

interface Entry {
  amount: number;
  note?: string;
}

interface Clock {
  now(): number;
}

type Outcome = { ok: true; left: number } | { ok: false; reason: string };

class Low extends Error {}

class Base {
  protected n = 30;
  protected calls = 0;

  protected least(): number {
    return 11;
  }

  protected guard(): boolean {
    return this.n >= this.least();
  }
}

let total = 0;

// Methods that take 10 from an account, in many shapes.
// host: Account
export class Account extends Base {
  static readonly STEP = 10;
  private readonly margin = -(-10);
  private items: Entry[] = [];
  private names = new Map<string, number>();
  private last?: Entry;
  private other: Account | null = null;
  private maybe: number | undefined;
  private rule = new Rule();
  private strict = new StrictRule();
  private only = new OnlyRule();
  private clock: Clock = { now: () => 3 };
  private callback = (): void => {};
  private readonly hook: () => void = () => {
    this.n = 0;
  };

  protected override least(): number {
    return 10;
  }

  get left(): number {
    return this.n;
  }

  set left(n: number) {
    this.calls++;
    this.n = n;
  }

  // expect: proved it never waits
  plain(): boolean {
    if (this.n < 10) return false;
    this.n -= 10;
    return true;
  }

  // expect: wrong guard
  wrongGuard(): boolean {
    if (this.n <= 10) return false; // here
    this.n -= 10;
    return true;
  }

  // expect: wrong update
  wrongUpdate(): boolean {
    if (this.n < 10) return false;
    this.n -= 9; // here
    return true;
  }

  // expect: proved
  constants(): boolean {
    if (this.n < limits.LIMIT) return false;
    this.n -= Account.STEP;
    this.n += LIMIT - this.margin;
    return true;
  }

  // expect: proved
  inherited(): boolean {
    if (!this.guard()) return false;
    this.n -= this.least();
    return true;
  }

  // expect: wrong guard
  fromBase(): boolean {
    if (this.n < super.least()) return false; // here
    this.n -= 10;
    return true;
  }

  // expect: proved
  functions(): boolean {
    if (!enough(this.n) || !limits.enough(this.n, 3)) return false;
    this.n = clamp(this.n - 10);
    return true;
  }

  // expect: proved
  throws(): void {
    check(this.n);
    if (this.n < 10) throw new Low("low");
    this.n -= 10;
  }

  // expect: wrong failure
  wrongThrow(): void {
    if (this.n < 11) throw new Low("low"); // here
    this.n -= 10;
  }

  // expect: proved
  caught(): boolean {
    try {
      check(this.n);
      this.n -= 10;
    } catch (error) {
      console.warn("refused", error);
      return false;
    } finally {
      this.calls++;
    }
    return true;
  }

  // expect: proved
  finallyReturns(): boolean {
    let done = false;
    try {
      if (this.n < 10) return done;
      done = true;
      return done;
    } finally {
      if (done) this.n -= 10;
      done = false;
    }
  }

  // expect: wrong refusal-after-write
  forgetsToUndo(): boolean {
    try {
      this.n -= 10; // here
      if (this.n < 0) throw new Low();
      return true;
    } catch {
      return false;
    }
  }

  // expect: proved
  undoes(): boolean {
    const before = this.n;
    try {
      this.n -= 10;
      if (this.n < 0) throw new Low();
      return true;
    } catch {
      this.n = before;
      return false;
    }
  }

  // expect: proved
  outcome(): Outcome {
    if (this.n < 10) return { ok: false, reason: `only ${this.n}` };
    this.n -= 10;
    const left = this.n;
    return { ok: true, left };
  }

  // expect: proved
  async promised(): Promise<boolean> {
    if (this.n < 10) return false;
    this.n -= 10;
    return true;
  }

  // expect: unsupported await lets other calls run
  async waits(): Promise<boolean> {
    if (this.n < 10) return false;
    await Promise.resolve();
    this.n -= 10;
    return true;
  }

  // expect: proved
  accessors(): boolean {
    if (this.left < 10) return false;
    this.left -= 10;
    return true;
  }

  // expect: proved arrow keeps the function it starts with
  callsArrow(): boolean {
    return this.arrow(10);
  }

  private arrow = (by: number): boolean => {
    const { n } = this;
    if (n < by) return false;
    this.n = n - by;
    return true;
  };

  // expect: proved
  loops(): boolean {
    if (this.n < 10) return false;
    for (let i = 0; i < 4; i++) {
      if (i === 1) continue;
      this.n -= i;
    }
    let i = 0;
    while (true) {
      if (i++ === 5) break;
      --this.n;
    }
    do this.n += 1;
    while (this.n < 0);
    this.n -= 1;
    return true;
  }

  // expect: unsupported a loop
  unbounded(): boolean {
    for (const item of this.items) this.n -= item.amount;
    return true;
  }

  // expect: proved
  switches(): boolean {
    switch (this.n >= 10 ? 1 : 0) {
      case 0:
        return false;
      case 1:
        this.n -= 4;
      default:
        this.n -= 6;
        break;
    }
    return true;
  }

  // expect: proved
  labels(): boolean {
    outer: for (;;) {
      for (;;) {
        if (this.n < 10) break outer;
        this.n -= 10;
        return true;
      }
    }
    return false;
  }

  // expect: proved logging to the console
  elsewhere(): boolean {
    if (this.n < 10) return false;
    this.n -= 10;
    const entry: Entry = { amount: 10 };
    this.items.push(entry, { amount: 3, note: "x" });
    this.items[0] = { ...entry, amount: 4 };
    this.items.sort((a, b) => a.amount - b.amount);
    this.names.set("a", this.items.filter((e) => e.amount > this.n).length);
    this.last = { amount: 3 };
    this.last.note?.trim();
    if (this.other) this.other.calls = 3;
    total += 10;
    console.log(`left ${this.n}`, this.names.size / 2);
    return true;
  }

  // expect: unsupported a write to n through another reference
  alias(): boolean {
    if (this.other) this.other.n = 3;
    return true;
  }

  // expect: proved
  objects(): boolean {
    const box = { left: this.n, more: { by: 10 } };
    const same = box;
    same.left -= box.more.by;
    if (box.left < 0) return false;
    this.n = box.left;
    return true;
  }

  // expect: unsupported depends on a value
  shared(): boolean {
    const box = { left: 10 };
    this.names.forEach(() => box);
    if (this.n < box.left) return false;
    this.n -= 10;
    return true;
  }

  // expect: proved
  optional(): boolean {
    const n: number | undefined = this.n < 10 ? undefined : this.n;
    if (n === undefined) return false;
    this.n -= 10;
    return true;
  }

  // expect: proved
  operators(): boolean {
    const low = this.n < 10 || !(this.n >= 10);
    const safe = Number.isSafeInteger(this.n) && typeof this.n === "number";
    if (low || !safe) return false;
    this.n = Math.abs(-this.n) * 1 - 10;
    this.maybe ??= 3;
    this.maybe += 1;
    return !!this.n || this.n === 0;
  }

  // expect: unsupported depends on a value
  divides(): boolean {
    if (this.n < 10) return false;
    this.n = Math.floor(this.n / 2);
    return true;
  }

  // expect: wrong precision
  grows(): boolean {
    this.n = this.n * 9007199254740991;
    return true; // here
  }

  // expect: proved
  rules(): boolean {
    if (!this.only.allows(this.n) || !new OnlyRule().allows(this.n)) return false;
    this.n -= 10;
    return true;
  }

  // expect: unsupported this.rule.allows is chosen at run time
  overridden(): boolean {
    return this.rule.allows(this.n);
  }

  // expect: wrong guard
  strictRule(): boolean {
    if (!this.strict.allows(this.n)) return false; // here
    this.n -= 10;
    return true;
  }

  // expect: unsupported this.clock.now is chosen at run time
  interfaces(): boolean {
    return this.clock.now() > 3;
  }

  // expect: unsupported hook is a function value
  hooks(): boolean {
    this.last?.note?.toString();
    const { hook } = this;
    hook();
    return true;
  }

  // expect: unsupported assigns to something outside
  closures(): boolean {
    this.items.forEach((e) => {
      this.n -= e.amount;
    });
    return true;
  }

  // expect: unsupported bump is used as a value
  method(): boolean {
    this.items.forEach(this.bump);
    return true;
  }

  private bump(): void {
    this.n++;
  }

  // expect: unsupported assigns to something outside
  nested(): boolean {
    const change = this.adder();
    this.items.forEach(change);
    return true;
  }

  private adder(): () => void {
    const self = this;
    function add(): void {
      self.n += 1;
    }
    return add;
  }

  // expect: unsupported depends on a value
  hopes(): boolean {
    if (this.n < 10) return false;
    try {
      JSON.parse("{");
      this.n -= 10;
    } catch {
      this.calls = 0;
    }
    return true;
  }

  // expect: proved
  order(): boolean {
    let n = this.n;
    const sum = n + (n = 5) + n++ + n;
    if (sum < 26) return false;
    const { calls: low = this.least(), margin } = this;
    this.n = sum - margin - 16;
    this.calls = low;
    return true;
  }

  // expect: wrong update
  selfish(): boolean {
    if (this.n < 10) return false;
    const gap = this.counted().margin;
    this.n -= gap; // here
    return true;
  }

  private counted(): this {
    this.n += 1;
    return this;
  }

  // expect: unsupported other code gets a reference to the object
  leaks(): boolean {
    structuredClone(this);
    return true;
  }

  // expect: unsupported cannot tell which property
  dynamic(key: "n" | "calls"): boolean {
    this[key] = 3;
    return true;
  }

  // expect: unsupported is a generator
  *generates(): Generator<boolean> {
    yield true;
  }
}
