import { SafeBank } from "./bank";
import type { Posting } from "./posting";
import { StandardPosting } from "./standard-posting";
import { ReversePosting } from "./reverse-posting";
import { Tracer } from "../src/index";

// @lucid.part Bank
/** Buggy: reads the balances, awaits, then writes what it read minus 10. */
export class RacyBank extends SafeBank {
  private readonly racyBook = this.book;
  constructor(private readonly t: Tracer) {
    super(t);
  }
  override set(alice: number, bob: number) {
    [this.racyBook.accounts.get(1)!.balance, this.racyBook.accounts.get(2)!.balance] = [alice, bob];
  }
  override async transfer(teller: number) {
    const [a, b] = [this.racyBook.accounts.get(1)!.balance, this.racyBook.accounts.get(2)!.balance];
    if (a < 10) return false;
    // @lucid.yield this.t teller
    await this.t.checkpoint(teller); // lucid:generated
    const writer: Posting = teller === 1 ? new StandardPosting() : new ReversePosting();
    // Read the teller's account first, then orient the transfer Alice to Bob.
    const first = this.racyBook.accounts.get(teller)!;
    const second = this.racyBook.accounts.get(3 - teller)!;
    let source = first;
    let destination = second;
    if (teller === 2) {
      source = destination;
      destination = first;
    }
    writer.post(source, destination, a, b);
    const afterAlice = this.racyBook.accounts.get(1)!.balance;
    const afterBob = this.racyBook.accounts.get(2)!.balance;
    // @lucid.commit Teller.transfer this.t teller alice=afterAlice bob=afterBob
    this.t.step("transfer").actor("Teller", teller).set("alice", afterAlice).set("bob", afterBob).emit(); // lucid:generated
    return true;
  }
  override balances(): [number, number] {
    return [this.racyBook.accounts.get(1)!.balance, this.racyBook.accounts.get(2)!.balance];
  }
}
