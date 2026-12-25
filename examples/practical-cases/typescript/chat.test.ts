import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

/** The server and one app. Each message is only its number. */
class Chat {
  sent: number[] = [];
  listens = false;
  shown = new Set<number>();
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  /** Sends two messages. An app that listens gets them as news. */
  async write(): Promise<number> {
    for (const message of [1, 2]) {
      await this.diary.checkpoint(1); // The app may come in here.
      this.sent.push(message);
      if (this.listens) this.shown.add(message);
      this.log("write");
    }
    return 2;
  }

  /** Listens first, and then loads the old messages. */
  async start(): Promise<number> {
    await this.diary.checkpoint(2); // A message may come in here.
    this.listens = true;
    this.log("listen", "App");
    await this.diary.checkpoint(2); // And here, on the way to the server.
    const answer = [...this.sent];
    this.log("load", "App");
    await this.diary.checkpoint(2); // And here, on the way back.
    this.shown = new Set([...this.shown, ...answer]);
    this.log("show", "App");
    return 3;
  }

  log(step: string, actor?: string) {
    const event = this.diary.step(step);
    if (actor) event.actor(actor);
    event
      .set("sent", this.sent.length)
      .set("shown", [...this.shown])
      .emit();
  }
}

it("shows every message", async () => {
  await explore("new-messages.qed", (diary) => {
    const chat = new Chat(diary);
    return {
      calls: { Writer: () => chat.write(), App: () => chat.start() },
      state: () => ({ sent: chat.sent.length, shown: [...chat.shown] }),
    };
  });
});
