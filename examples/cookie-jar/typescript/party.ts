// Two kids empty one jar at the same time, and the jar keeps a diary.
import { setTimeout } from "node:timers/promises";
import { sinks, Tracer } from "@qedo/trace";

class SharedJar {
  cookies = 3;
  eaten = 0;
  diary = new Tracer(sinks.jsonLines((line) => process.stdout.write(line)));

  /** Gives a kid one cookie, or says no when the jar is empty. */
  async take(kid: number): Promise<boolean> {
    await reachIn();
    const seen = this.cookies;
    if (seen === 0) return false;
    this.cookies = seen - 1;
    this.eaten++;
    const { cookies, eaten } = this;
    this.diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit();
    return true;
  }
}

/** Getting a cookie out of a jar takes a moment. */
const reachIn = () => setTimeout(50);

const jar = new SharedJar();
jar.diary.init().set("cookies", jar.cookies).set("eaten", jar.eaten).emit();
const eatAll = async (kid: number) => {
  while (await jar.take(kid));
};
await Promise.all([eatAll(1), eatAll(2)]);
jar.diary.end().set("cookies", jar.cookies).set("eaten", jar.eaten).emit();
