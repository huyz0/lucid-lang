/**
 * Three implementations of `examples/bank.lucid`. Transfers are async (they
 * "talk to a ledger"), so two tellers can interleave between awaits.
 */
import type { Posting } from "./posting";
import { StandardPosting } from "./standard-posting";
import { ReversePosting } from "./reverse-posting";
import { Book } from "./accounts";
import { Tracer } from "../src/index";

// @lucid.package bank
// @lucid.model Bank Bank
// @lucid.default
// @lucid.include accounts.ts
// @lucid.include bank-state.ts
// @lucid.include racy-bank.ts
// @lucid.include bank-math.ts
// @lucid.include bank-ledger.ts
// @lucid.include posting.ts
// @lucid.include standard-posting.ts
// @lucid.include reverse-posting.ts
// @lucid.state alice bob
// @lucid.reset set
// @lucid.observe balances
// @lucid.action Teller.transfer transfer
// @lucid.enabled alice >= 10
// @lucid.ensures alice == old(alice) - 10
// @lucid.ensures bob == old(bob) + 10
// @lucid.done alice < 10
// @lucid.invariant "money is conserved": alice + bob == 30
// @lucid.possible "Bob can get everything": bob == 30
export interface Bank {
  set(alice: number, bob: number): void;
  transfer(teller: number): Promise<boolean>;
  balances(): [number, number];
}

/** Correct: reads and writes in one synchronous section, after the await. */
export class SafeBank implements Bank {
  protected readonly book = new Book();
  openAccount(id: number) { return this.book.openAccount(id); }
  closeAccount(id: number) { return this.book.closeAccount(id); }
  constructor(private readonly tracer: Tracer) {}
  set(alice: number, bob: number) {
    [this.book.accounts.get(1)!.balance, this.book.accounts.get(2)!.balance] = [alice, bob];
  }
  async transfer(teller: number) {
    // @lucid.yield this.tracer teller
    await this.tracer.checkpoint(teller); // lucid:generated
    if (this.book.accounts.get(1)!.balance < 10) return false;
    const writer: Posting = teller === 1 ? new StandardPosting() : new ReversePosting();
    // Read the teller's account first, then orient the transfer Alice to Bob.
    const first = this.book.accounts.get(teller)!;
    const second = this.book.accounts.get(3 - teller)!;
    let source = first;
    let destination = second;
    if (teller === 2) {
      source = destination;
      destination = first;
    }
    writer.post(source, destination, this.book.accounts.get(1)!.balance, this.book.accounts.get(2)!.balance);
    const afterAlice = this.book.accounts.get(1)!.balance;
    const afterBob = this.book.accounts.get(2)!.balance;
    // @lucid.commit Teller.transfer this.tracer teller alice=afterAlice bob=afterBob
    this.tracer.step("transfer").actor("Teller", teller).set("alice", afterAlice).set("bob", afterBob).emit(); // lucid:generated
    return true;
  }
  balances(): [number, number] {
    return [this.book.accounts.get(1)!.balance, this.book.accounts.get(2)!.balance];
  }
  balanceOf(id: number) { return this.book.accounts.get(id)?.balance; }

  async transferBetween(teller: number, from: number, to: number, amount: number) {
    const oldSource = this.book.accounts.get(from);
    const oldTarget = this.book.accounts.get(to);
    await this.tracer.checkpoint(teller);
    const source = this.book.accounts.get(from);
    const target = this.book.accounts.get(to);
    if (!source || !target) return false;
    if (oldSource !== source) return false;
    if (oldTarget !== target) return false;
    if (!Number.isSafeInteger(amount) || from === to || amount <= 0 || source.balance < amount || target.balance > 2147483647 - amount) return false;
    source.balance -= amount;
    target.balance += amount;
    return true;
  }

}

/** Buggy: refuses to empty Alice's account (`>` where the design says `>=`). */
export class StrictBank extends SafeBank {
  override async transfer(teller: number) {
    return this.balances()[0] > 10 && super.transfer(teller);
  }
}

// @lucid.model BankLimit
// @lucid.var remaining: 0..2 = 2
// @lucid.action spend
// @lucid.enabled remaining > 0
// @lucid.ensures remaining == old(remaining) - 1
// @lucid.done remaining == 0
// @lucid.possible "limit reached": remaining == 0

// @lucid.model Inventory
// @lucid.include bank-state.ts
// @lucid.action ship
// @lucid.enabled stock > 0
// @lucid.ensures stock == old(stock) - 1
// @lucid.done stock == 0
// @lucid.possible "sold out": stock == 0
