import { Stage } from "./limits";

// An enum and a private field.
// host: Job
export class Job {
  #stage = Stage.New;
  runs = 0;

  // expect: proved
  start(): boolean {
    if (this.#stage !== Stage.New) return false;
    this.#stage = Stage.Running;
    this.runs++;
    return true;
  }

  // expect: wrong guard
  restart(): boolean {
    switch (this.#stage) {
      case Stage.Running:
        return false;
      default:
        this.#stage = Stage.Running;
        return true; // here
    }
  }
}
