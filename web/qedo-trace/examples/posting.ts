import type { Account } from "./accounts";

// @qedo.part Bank

export interface Posting {
  post(source: Account, destination: Account, a: number, b: number): void;
}
