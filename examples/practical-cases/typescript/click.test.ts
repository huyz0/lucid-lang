import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

class Bank {
  paid = false;
  charged = 0;
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  /** Takes the money for the robot, but only once. */
  async pay(click: number): Promise<boolean> {
    await this.diary.checkpoint(click); // Another click may come in here.
    const seen = this.paid;
    if (!seen) {
      this.paid = true;
      this.charged++;
    }
    const { paid, charged } = this;
    this.diary.step("pay").actor("Click", click).set("paid", paid).set("charged", charged).emit();
    return true;
  }
}

it("takes the money once for a double click", async () => {
  await explore("double-click.qed", (diary) => {
    const bank = new Bank(diary);
    return {
      calls: { "Click 1": () => bank.pay(1), "Click 2": () => bank.pay(2) },
      state: () => ({ paid: bank.paid, charged: bank.charged }),
    };
  });
});
