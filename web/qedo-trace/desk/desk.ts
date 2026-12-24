/** `examples/desk.qed` in TypeScript: a class without methods for tests. */

// @qedo.package desk
// @qedo.model Help_desk Desk
// @qedo.field now helping
// @qedo.action join join
// @qedo.action call call
// @qedo.action finish finish
// @qedo.action close close
export class Desk {
  private _open = true;
  private readonly line: number[] = [];
  protected helping: number | null = null;
  protected readonly helped = new Set<number>();

  /** Whether kids can still join. */
  get open(): boolean {
    return this._open;
  }

  /** Puts a kid at the end of the line. */
  join(kid: number): boolean {
    if (!this._open || this.line.includes(kid)) return false;
    this.line.push(kid);
    return true;
  }

  /** Helps the first kid of the line. */
  call(): boolean {
    if (this.helping !== null || this.line.length === 0) return false;
    this.helping = this.line.shift() ?? null;
    return true;
  }

  /** Says goodbye to the kid. */
  finish(): boolean {
    if (this.helping === null) return false;
    this.helped.add(this.helping);
    this.helping = null;
    return true;
  }

  /** Lets nobody else join. */
  close(): boolean {
    const was = this._open;
    this._open = false;
    return was;
  }
}

/** Buggy: a kid that leaves is not noted. */
export class Forgetful extends Desk {
  override finish(): boolean {
    const busy = this.helping !== null;
    this.helping = null;
    return busy;
  }
}
