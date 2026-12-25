import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

class Team {
  admins = [1, 2];
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  /** Lets an admin leave, but never the last one. */
  async leave(admin: number): Promise<boolean> {
    await this.diary.checkpoint(admin); // The other one may come in here.
    const enough = this.admins.length > 1;
    if (!enough) return false;
    this.admins = this.admins.filter((other) => other !== admin);
    this.diary.step("leave").actor("Admin", admin).set("admins", this.admins).emit();
    return true;
  }
}

it("keeps an admin when both leave at once", async () => {
  await explore("last-admin.qed", (diary) => {
    const team = new Team(diary);
    return {
      calls: { "Admin 1": () => team.leave(1), "Admin 2": () => team.leave(2) },
      state: () => ({ admins: team.admins }),
    };
  });
});
