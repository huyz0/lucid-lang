/** Helpers in another module. */
export const LIMIT = 5 * 2;

export enum Stage {
  New,
  Running = 4,
  Done,
}

export function enough(n: number, least = LIMIT): boolean {
  return n >= least;
}

export const clamp = (n: number): number => Math.max(0, Math.min(n, 1000));

export default function check(n: number): void {
  if (n < LIMIT) throw new Error(`too low: ${n}`);
}

export class Rule {
  allows(n: number): boolean {
    return n >= 10;
  }
}

export class StrictRule extends Rule {
  override allows(n: number): boolean {
    return n >= 11;
  }
}

export class OnlyRule {
  allows(n: number): boolean {
    return n >= 10;
  }
}
