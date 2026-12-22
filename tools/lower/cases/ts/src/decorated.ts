function twice(
  method: () => boolean,
  _: ClassMethodDecoratorContext,
): () => boolean {
  return function (this: unknown) {
    return method.call(this) && method.call(this);
  };
}

/** The code that runs is not the code of the method. */
// host: Decorated
export class Decorated {
  private n = 30;

  // expect: unsupported a decorator can replace take
  @twice
  take(): boolean {
    if (this.n < 10) return false;
    this.n -= 10;
    return true;
  }
}
