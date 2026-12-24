import type { Tracer } from "@qedo/trace";
import { explore } from "@qedo/trace/explore";
import { it } from "vitest";

class SharedJar {
  cookies = 3;
  eaten = 0;
  diary: Tracer;

  constructor(diary: Tracer) {
    this.diary = diary;
  }

  async take(kid: number): Promise<boolean> {
    await this.diary.checkpoint(kid); // Somebody else may come in here.
    const seen = this.cookies;
    if (seen === 0) return false;
    this.cookies = seen - 1;
    this.eaten++;
    const { cookies, eaten } = this;
    this.diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit();
    return true;
  }
}

it("lets two kids take at once", async () => {
  await explore("cookie-jar.qed", (diary) => {
    const jar = new SharedJar(diary);
    return {
      calls: { "Kid 1": () => jar.take(1), "Kid 2": () => jar.take(2) },
      state: () => ({ cookies: jar.cookies, eaten: jar.eaten }),
    };
  });
});
