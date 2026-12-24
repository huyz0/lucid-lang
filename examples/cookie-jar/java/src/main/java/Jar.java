class Jar {
  private int cookies = 3;
  private int eaten = 0;

  /** Gives a kid one cookie, or says no when the jar is empty. */
  boolean take(int kid) {
    if (cookies == 0) return false;
    cookies--;
    eaten++;
    return true;
  }

  int getCookies() {
    return cookies;
  }

  int getEaten() {
    return eaten;
  }
}
