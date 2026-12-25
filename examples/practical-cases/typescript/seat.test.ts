import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

/** One seat, and a bank that can hold money. Seat 0: nobody has it. */
class Theatre {
  seat = 0;
  sold = false;
  held = new Set<number>();
  paid = new Set<number>();
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  /** Returns whether the guest got the seat. They may still lose it again. */
  async buy(guest: number): Promise<boolean> {
    await this.diary.checkpoint(guest); // The others may come in here.
    if (this.seat !== 0) return false;
    this.seat = guest;
    this.log("take_seat", guest);

    await this.diary.checkpoint(guest); // And here, on the way to the bank.
    this.held.add(guest);
    this.log("hold_money", guest);

    await this.diary.checkpoint(guest); // And here, on the way back.
    const mine = this.seat === guest;
    if (mine) this.sold = true;
    this.log("sell", guest);

    // Nobody can take a sold seat, so what we know stays true.
    this.held.delete(guest);
    if (mine) this.paid.add(guest);
    this.log("settle", guest);
    return true;
  }

  async timeIsUp(): Promise<boolean> {
    await this.diary.checkpoint(3);
    if (this.seat === 0 || this.sold) return false;
    this.seat = 0;
    this.log("time_is_up");
    return true;
  }

  state() {
    return { seat: this.seat, sold: this.sold, held: [...this.held], paid: [...this.paid] };
  }

  log(step: string, guest?: number) {
    const event = this.diary.step(step);
    if (guest) event.actor("Guest", guest);
    for (const [name, value] of Object.entries(this.state())) event.set(name, value);
    event.emit();
  }
}

it("sells the seat once", async () => {
  await explore("one-seat.qed", (diary) => {
    const theatre = new Theatre(diary);
    return {
      calls: {
        "Guest 1": async () => ((await theatre.buy(1)) ? 4 : 0),
        "Guest 2": async () => ((await theatre.buy(2)) ? 4 : 0),
        Clock: () => theatre.timeIsUp(),
      },
      state: () => theatre.state(),
    };
  });
});
