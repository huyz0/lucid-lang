import io.github.huyz0.qedo.Sinks;
import io.github.huyz0.qedo.Tracer;

/** Two kids empty one jar at the same time, and the jar keeps a diary. */
class Party {
  static class SharedJar {
    int cookies = 3;
    int eaten = 0;
    final Tracer diary = new Tracer(Sinks.jsonLines(System.out));

    /** Gives a kid one cookie, or says no when the jar is empty. */
    synchronized boolean take(int kid) {
      int seen = cookies;
      if (seen == 0) return false;
      reachIn();
      cookies = seen - 1;
      eaten++;
      diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit();
      return true;
    }
  }

  /** Getting a cookie out of a jar takes a moment. */
  static void reachIn() {
    try {
      Thread.sleep(50);
    } catch (InterruptedException e) {
      throw new IllegalStateException(e);
    }
  }

  public static void main(String[] args) throws InterruptedException {
    var jar = new SharedJar();
    jar.diary.init().set("cookies", jar.cookies).set("eaten", jar.eaten).emit();
    var ana = new Thread(() -> { while (jar.take(1)) {} });
    var ben = new Thread(() -> { while (jar.take(2)) {} });
    ana.start();
    ben.start();
    ana.join();
    ben.join();
    jar.diary.end().set("cookies", jar.cookies).set("eaten", jar.eaten).emit();
  }
}
