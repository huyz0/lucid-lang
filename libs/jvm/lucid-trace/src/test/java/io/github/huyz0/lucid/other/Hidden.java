package io.github.huyz0.lucid.other;

/** A record in another package whose class is not public: writing it needs setAccessible. */
public final class Hidden {
  private Hidden() {}

  record Point(int x) {}

  public static Object point(int x) {
    return new Point(x);
  }
}
