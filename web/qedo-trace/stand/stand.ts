/** `examples/stand.qed` in TypeScript: methods that say in different ways that they refused. */

// @qedo.package stand
// @qedo.model Lemonade_stand Stand
// @qedo.state cups
// @qedo.reset reset
// @qedo.observe observe
// @qedo.action pour pour
// @qedo.action sell sell
// @qedo.action give give
// @qedo.action spill spill
export class Stand {
  protected cups = 0;

  reset(cups: number) {
    this.cups = cups;
  }

  observe(): [number] {
    return [this.cups];
  }

  /** Throws if the cups do not fit. */
  async pour(n: number): Promise<void> {
    if (this.cups + n > 3) throw new Error("there is no room for more cups");
    this.cups += n;
  }

  /** The price of a cup. Throws if there is none. */
  sell(): number {
    if (this.cups === 0) throw new Error("sold out");
    this.cups -= 1;
    return 25;
  }

  /** Whether there were enough cups. */
  give(n: number) {
    if (n > this.cups) return false;
    this.cups -= n;
    return true;
  }

  spill() {
    this.cups = 0;
  }
}

/** Buggy: it fills the last cups before it notices that there are too many. */
export class Hasty extends Stand {
  override async pour(n: number) {
    const all = this.cups + n;
    this.cups = Math.min(all, 3);
    if (all > 3) throw new Error("there is no room for more cups");
  }
}

/** Buggy: a mistake in the code is not a refusal. */
export class Broken extends Stand {
  override sell(): number {
    if (this.cups === 0) return (undefined as unknown as Stand).sell();
    return super.sell();
  }
}
