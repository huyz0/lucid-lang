import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.util.ArrayList;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;
import org.junit.jupiter.api.Test;

class RestartTest {
  static final ExecutorService threads = Executors.newCachedThreadPool(work -> {
    var thread = new Thread(work);
    thread.setDaemon(true);
    return thread;
  });
  static final HttpClient client = HttpClient.newHttpClient();

  /** A real web server, but its work is only to wait. */
  static class Server {
    final HttpServer http = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
    volatile boolean leaving = false;

    Server() throws IOException {
      http.setExecutor(threads);
      http.createContext("/", exchange -> answer(exchange));
      http.start();
    }

    void answer(HttpExchange exchange) throws IOException {
      String path = exchange.getRequestURI().getPath();
      int status = 200;
      if (path.equals("/ready")) {
        if (leaving) status = 503; // The sign on the door.
      } else {
        pause(path.equals("/slow") ? 2000 : 20);
      }
      byte[] text = "Here you are".getBytes();
      exchange.getResponseHeaders().set("Connection", "close"); // Each guest is a new one.
      exchange.sendResponseHeaders(status, text.length);
      try (var body = exchange.getResponseBody()) {
        body.write(text);
      }
    }

    void stop() {
      leaving = true;
      pause(1000); // The load balancer notices.
      http.stop(10); // Closes the door, and waits up to 10 seconds for the last answer.
    }

    /** Returns whether there was a good answer. */
    boolean ask(String path) {
      var address = URI.create("http://127.0.0.1:" + http.getAddress().getPort() + path);
      try {
        var response = client.send(HttpRequest.newBuilder(address).build(), BodyHandlers.ofString());
        return response.statusCode() == 200;
      } catch (IOException | InterruptedException e) {
        return false;
      }
    }
  }

  static void pause(int milliseconds) {
    try {
      Thread.sleep(milliseconds);
    } catch (InterruptedException e) {
      throw new IllegalStateException(e);
    }
  }

  @Test
  void restart() throws Exception {
    var old = new Server();
    var fresh = new Server();
    assertTrue(old.ask("/ready"), "ready at the start");

    // The pretend load balancer sends everybody to the same server.
    var target = new AtomicReference<>(old);
    var busy = new AtomicBoolean(true);
    var lost = new AtomicInteger();
    Runnable customer = () -> {
      while (busy.get()) if (!target.get().ask("/")) lost.incrementAndGet();
    };
    var customers = new ArrayList<Future<?>>();
    for (int i = 0; i < 3; i++) customers.add(threads.submit(customer));
    var slow = threads.submit(() -> old.ask("/slow"));
    pause(200);

    var stopping = threads.submit(old::stop);
    pause(100); // It takes a moment until the load balancer looks.
    if (!old.ask("/ready")) target.set(fresh);
    stopping.get();
    busy.set(false);
    for (var done : customers) done.get();
    fresh.stop();

    assertEquals(0, lost.get(), "lost requests");
    assertTrue(slow.get(), "the slow request");
    assertSame(fresh, target.get(), "the server at the end");
  }
}
