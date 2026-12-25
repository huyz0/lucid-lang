import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

/** The text of the page is only a number here: how many changes are in it. */
class Page {
  changes = 0;
  version = 0;
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  /** Opens the page, changes the text, and saves it. */
  async edit(writer: number): Promise<number> {
    await this.diary.checkpoint(writer); // The other one may come in here.
    const copy = this.changes;
    const seen = this.version;
    this.log("open", writer);
    await this.diary.checkpoint(writer); // And here.
    return this.save(writer, copy + 1, seen) ? 2 : 1;
  }

  save(writer: number, text: number, seen: number): boolean {
    if (seen !== this.version) return false;
    this.changes = text;
    this.version++;
    this.log("save", writer);
    return true;
  }

  log(step: string, writer: number) {
    const { changes, version } = this;
    this.diary
      .step(step)
      .actor("Writer", writer)
      .set("changes", changes)
      .set("version", version)
      .emit();
  }
}

it("never loses a change", async () => {
  await explore("shared-page.qed", (diary) => {
    const page = new Page(diary);
    return {
      calls: { "Writer 1": () => page.edit(1), "Writer 2": () => page.edit(2) },
      state: () => ({ changes: page.changes, version: page.version }),
    };
  });
});
