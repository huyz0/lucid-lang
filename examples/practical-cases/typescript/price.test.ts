import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

/** Knows the versions of the price. A tag with 0 is missing. */
class Shelf {
  book = 1;
  tag = 0;
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  /** Looks for a tag, and makes one if there is none. */
  async visit(): Promise<number> {
    await this.diary.checkpoint(1); // The owner may come in here.
    if (this.tag !== 0) return 0;
    const seen = this.book;
    this.log("look", "Visitor");
    await this.diary.checkpoint(1); // And here.
    this.write("fill", "Visitor", seen);
    return 2;
  }

  /** Changes the book first, and then the tag. */
  async newPrice(): Promise<number> {
    await this.diary.checkpoint(2); // The visitor may come in here.
    this.book = 2;
    this.log("save", "Owner");
    await this.diary.checkpoint(2); // And here.
    this.write("new_tag", "Owner", 2);
    return 2;
  }

  write(step: string, actor: string, version: number) {
    if (this.tag < version) {
      this.tag = version;
    }
    this.log(step, actor);
  }

  log(step: string, actor: string) {
    this.diary.step(step).actor(actor).set("book", this.book).set("tag", this.tag).emit();
  }
}

it("never puts an older price over a newer one", async () => {
  await explore("old-price.qed", (diary) => {
    const shelf = new Shelf(diary);
    return {
      calls: { Visitor: () => shelf.visit(), Owner: () => shelf.newPrice() },
      state: () => ({ book: shelf.book, tag: shelf.tag }),
    };
  });
});
