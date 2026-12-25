import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

class SearchBox {
  latest = 0;
  shown = 0;
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  async search(id: number): Promise<number> {
    const mine = ++this.latest;
    this.log("ask", id);
    await this.diary.checkpoint(id); // Here the page waits for the server.
    if (mine !== this.latest) return 1;
    this.shown = mine;
    this.log("show", id);
    return 2;
  }

  log(step: string, id: number) {
    const { latest, shown } = this;
    this.diary.step(step).actor("Search", id).set("latest", latest).set("shown", shown).emit();
  }
}

it("never shows an older answer over a newer one", async () => {
  await explore("search-box.qed", (diary) => {
    const box = new SearchBox(diary);
    return {
      calls: { "Search 1": () => box.search(1), "Search 2": () => box.search(2) },
      state: () => ({ latest: box.latest, shown: box.shown }),
    };
  });
});
