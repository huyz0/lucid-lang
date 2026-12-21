import type { Account } from "./accounts";

// @lucid.part Bank

export interface Posting {
  post(source: Account, destination: Account, a: number, b: number): void;
}
