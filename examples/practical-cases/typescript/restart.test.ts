import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { setTimeout as sleep } from "node:timers/promises";
import { expect, it } from "vitest";

/** A real web server, but its work is only to wait. */
class Server {
  leaving = false;
  address = "";
  http = createServer(async (request, response) => {
    if (request.url === "/ready") {
      response.statusCode = this.leaving ? 503 : 200; // The sign on the door.
    } else {
      await sleep(request.url === "/slow" ? 1500 : 20);
    }
    if (this.leaving) response.setHeader("Connection", "close");
    response.end("Here you are");
  });

  async start(): Promise<Server> {
    await new Promise<void>((open) => this.http.listen(0, "127.0.0.1", open));
    this.address = `http://127.0.0.1:${(this.http.address() as AddressInfo).port}`;
    return this;
  }

  async stop() {
    this.leaving = true;
    await sleep(1000); // The load balancer notices.
    await new Promise((done) => this.http.close(done)); // Waits for the last answer.
  }

  /** Returns whether there was a good answer. */
  async ask(path: string): Promise<boolean> {
    try {
      const response = await fetch(this.address + path);
      await response.text();
      return response.ok;
    } catch {
      return false;
    }
  }
}

it("loses no request in a restart", async () => {
  const old = await new Server().start();
  const fresh = await new Server().start();
  expect(await old.ask("/ready"), "ready at the start").toBe(true);

  // The pretend load balancer sends everybody to the same server.
  let target = old;
  let busy = true;
  let lost = 0;
  const customer = async () => {
    while (busy) if (!(await target.ask("/"))) lost++;
  };
  const customers = [customer(), customer(), customer()];
  const slow = old.ask("/slow");
  await sleep(200);

  const stopping = old.stop();
  await sleep(100); // It takes a moment until the load balancer looks.
  if (!(await old.ask("/ready"))) target = fresh;
  await stopping;
  busy = false;
  await Promise.all(customers);
  await fresh.stop();

  expect(lost, "lost requests").toBe(0);
  expect(await slow, "the slow request").toBe(true);
  expect(target, "the server at the end").toBe(fresh);
}, 20_000);
