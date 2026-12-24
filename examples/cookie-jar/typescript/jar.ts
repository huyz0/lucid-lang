export class Jar {
  private cookies = 3;
  private eaten = 0;

  /** Gives a kid one cookie, or says no when the jar is empty. */
  take(kid: number): boolean {
    if (this.cookies === 0) return false;
    this.cookies--;
    this.eaten++;
    return true;
  }

  reset(cookies: number, eaten: number) {
    this.cookies = cookies;
    this.eaten = eaten;
  }

  observe(): [number, number] {
    return [this.cookies, this.eaten];
  }
}
