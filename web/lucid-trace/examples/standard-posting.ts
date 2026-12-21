import type { Account } from "./accounts";
import type { Posting } from "./posting";
import * as math from "./bank-math";

// @lucid.part Bank
export class StandardPosting implements Posting {
  post(source: Account, destination: Account, a: number, b: number): void {
    const payer = source;
    const payee = destination;
    payer.balance = math.debit(a);
    payee.balance = math.credit(b);
  }
}
