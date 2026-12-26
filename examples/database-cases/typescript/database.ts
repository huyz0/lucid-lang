import { once } from "node:events";
import { mkdtemp } from "node:fs/promises";
import { type AddressInfo, createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import EmbeddedPostgres from "embedded-postgres";

/** Starts a PostgreSQL of its own, with nothing in it. */
export async function startDatabase() {
  const login = {
    host: "localhost",
    port: await freePort(),
    user: "postgres",
    password: "password",
  };
  const server = new EmbeddedPostgres({
    ...login,
    databaseDir: await mkdtemp(join(tmpdir(), "database-")),
    persistent: false, // Deletes the folder at the end.
    onLog: () => {},
    autoRehydrateSymlinks: true, // Newer versions of npm leave this to us.
  });
  await server.initialise();
  await server.start();
  return { login, stop: () => server.stop() };
}

async function freePort(): Promise<number> {
  const server = createServer().listen(0, "localhost");
  await once(server, "listening");
  const { port } = server.address() as AddressInfo;
  server.close();
  await once(server, "close");
  return port;
}
