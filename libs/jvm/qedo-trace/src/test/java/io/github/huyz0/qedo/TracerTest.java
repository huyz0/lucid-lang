package io.github.huyz0.qedo;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import ch.qos.logback.classic.Logger;
import ch.qos.logback.classic.spi.ILoggingEvent;
import ch.qos.logback.core.read.ListAppender;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.slf4j.LoggerFactory;

class TracerTest {
  @Test
  void buildsEvents() {
    Sinks.Memory log = Sinks.memory();
    Tracer t = new Tracer(log).withRun("r1");
    t.init().set("x", 0).emit();
    t.step("go").actor("Server").set("x", 1).set("x", 2).emit();
    t.step("transfer").actor("Teller", 1).emit();
    t.step("on Ping").actor("Node", "ana").set("seen", Set.of(2, 1)).emit();
    t.end().set("x", 2).emit();
    assertEquals(
        List.of(
            "{\"init\":true,\"state\":{\"x\":0},\"run\":\"r1\",\"seq\":0}",
            "{\"step\":\"go\",\"actor\":\"Server\",\"state\":{\"x\":2},\"run\":\"r1\",\"seq\":1}",
            "{\"step\":\"transfer\",\"actor\":\"Teller\",\"id\":1,\"run\":\"r1\",\"seq\":2}",
            "{\"step\":\"on Ping\",\"actor\":\"Node\",\"id\":\"ana\",\"state\":{\"seen\":[1,2]},\"run\":\"r1\",\"seq\":3}",
            "{\"end\":true,\"state\":{\"x\":2},\"run\":\"r1\",\"seq\":4}"),
        log.events());
    assertTrue(log.lines().startsWith("{\"qedo\":{\"init\":true,"), log.lines());
    assertEquals(5, log.lines().split("\n").length);
    assertEquals("{\"step\":\"a\",\"seq\":0}", new Tracer(e -> {}).step("a").toJson());
  }

  @Test
  void writesJsonLines() {
    StringBuilder out = new StringBuilder();
    new Tracer(Sinks.jsonLines(out)).step("a").emit();
    assertEquals("{\"qedo\":{\"step\":\"a\",\"seq\":0}}\n", out.toString());
    Appendable broken = new Appendable() {
      @Override
      public Appendable append(CharSequence s) throws IOException {
        throw new IOException("disk full");
      }

      @Override
      public Appendable append(CharSequence s, int a, int b) throws IOException {
        throw new IOException("disk full");
      }

      @Override
      public Appendable append(char c) throws IOException {
        throw new IOException("disk full");
      }
    };
    new Tracer(Sinks.jsonLines(broken)).step("a").emit();
    List<String> got = new ArrayList<>();
    new Tracer(got::add).step("b").emit();
    assertEquals(List.of("{\"step\":\"b\",\"seq\":0}"), got);
  }

  @Test
  void writesThroughSlf4j() {
    Logger logger = (Logger) LoggerFactory.getLogger("qedo-test");
    ListAppender<ILoggingEvent> app = new ListAppender<>();
    app.start();
    logger.addAppender(app);
    new Tracer(Sinks.slf4j(logger)).step("c").set("x", 1).emit();
    ILoggingEvent e = app.list.get(0);
    assertEquals("qedo step", e.getMessage());
    assertEquals("qedo", e.getKeyValuePairs().get(0).key);
    assertEquals("{\"step\":\"c\",\"state\":{\"x\":1},\"seq\":0}", e.getKeyValuePairs().get(0).value);
  }
}
