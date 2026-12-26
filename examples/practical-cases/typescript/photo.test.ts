import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

/** A main database and its copy. Photo 0 is the old one, and 1 is the new one. */
class Album {
  main = 0;
  copy = 0;
  shown = 0;
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  /** Zoe saves her new photo, and then loads the page twice. */
  async visit(): Promise<number> {
    await this.diary.checkpoint(1); // The copy may catch up here.
    this.main = 1;
    const saved = this.main;
    this.log("save", "Zoe");
    for (let load = 0; load < 2; load++) {
      await this.diary.checkpoint(1); // And here.
      this.shown = this.read(saved);
      this.log("look", "Zoe");
    }
    return 3;
  }

  /** Reads from the copy if it is new enough. */
  read(saved: number): number {
    return this.copy >= saved ? this.copy : this.main;
  }

  /** The copy gets what is in the main database. */
  async catchUp() {
    await this.diary.checkpoint(2);
    this.copy = this.main;
    this.log("catch_up");
  }

  log(step: string, actor?: string) {
    const event = this.diary.step(step);
    if (actor) event.actor(actor);
    event.set("main", this.main).set("copy", this.copy).set("shown", this.shown).emit();
  }
}

it("shows the photo that was just saved", async () => {
  await explore("photo-copy.qed", (diary) => {
    const album = new Album(diary);
    return {
      calls: { Zoe: () => album.visit(), Copy: () => album.catchUp() },
      state: () => ({ main: album.main, copy: album.copy, shown: album.shown }),
    };
  });
});
