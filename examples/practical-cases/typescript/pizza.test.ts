import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

/** Knows about one order. */
class Kitchen {
  order = "Unknown";
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  async orderArrives() {
    await this.diary.checkpoint(1); // The others may come in here.
    if (this.order === "Unknown") {
      this.order = "Waiting";
    }
    this.log("order_arrives");
  }

  async cancelArrives() {
    await this.diary.checkpoint(2);
    if (this.order !== "InOven") {
      this.order = "Cancelled";
    }
    this.log("cancel_arrives");
  }

  async bake(): Promise<boolean> {
    await this.diary.checkpoint(3);
    if (this.order !== "Waiting") return false;
    this.order = "InOven";
    this.log("bake");
    return true;
  }

  log(step: string) {
    this.diary.step(step).set("order", this.order).emit();
  }
}

it("never bakes a cancelled pizza", async () => {
  await explore("pizza-order.qed", (diary) => {
    const kitchen = new Kitchen(diary);
    return {
      calls: {
        Order: () => kitchen.orderArrives(),
        Cancel: () => kitchen.cancelArrives(),
        Cook: () => kitchen.bake(),
      },
      state: () => ({ order: kitchen.order }),
    };
  });
});
