import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

/** The database: the lock, and the report with the turn that wrote it. */
class Database {
  turn = 0;
  free = true;
  report = 0;
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  /** What one server does: it takes the lock, and writes the report. */
  async work(server: number): Promise<number> {
    await this.diary.checkpoint(server); // The others may come in here.
    if (!this.free) return 0;
    this.free = false;
    const mine = ++this.turn;
    this.log("take_lock", server);
    await this.diary.checkpoint(server); // And here, while the server is slow.
    // One step, because both are in the same database:
    if (mine >= this.report) {
      this.report = mine;
    }
    if (mine === this.turn) {
      this.free = true;
    }
    this.log("write", server);
    return 2;
  }

  async timeIsUp(): Promise<boolean> {
    await this.diary.checkpoint(3);
    if (this.free) return false;
    this.free = true;
    this.log("time_is_up");
    return true;
  }

  log(step: string, server?: number) {
    const event = this.diary.step(step);
    if (server) event.actor("Server", server);
    event.set("turn", this.turn).set("free", this.free).set("report", this.report).emit();
  }
}

it("never puts an old report over a new one", async () => {
  await explore("day-report.qed", (diary) => {
    const database = new Database(diary);
    return {
      calls: {
        "Server 1": () => database.work(1),
        "Server 2": () => database.work(2),
        Clock: () => database.timeIsUp(),
      },
      state: () => ({ turn: database.turn, free: database.free, report: database.report }),
    };
  });
});
