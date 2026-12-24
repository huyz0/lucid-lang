package io.github.huyz0.qedo;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;
import java.util.concurrent.atomic.LongAccumulator;
import java.util.concurrent.atomic.LongAdder;
import org.junit.jupiter.api.Test;

class JsonTest {
  enum Colour { RED }

  record Point(int x, int y) {}

  record Broken(int x) {
    @Override
    public int x() {
      throw new IllegalStateException("no");
    }
  }

  @Test
  void writesValuesFromCode() {
    assertEquals("null", Json.write(null));
    assertEquals("true", Json.write(true));
    assertEquals("3", Json.write(3));
    assertEquals("3", Json.write(3L));
    assertEquals("3", Json.write((short) 3));
    assertEquals("3", Json.write((byte) 3));
    assertEquals("12345678901234567890", Json.write(new BigInteger("12345678901234567890")));
    assertEquals("9007199254740993", Json.write(new AtomicLong(9007199254740993L)));
    assertEquals("3", Json.write(new AtomicInteger(3)));
    LongAdder adder = new LongAdder();
    adder.add(9007199254740993L);
    assertEquals("9007199254740993", Json.write(adder));
    LongAccumulator most = new LongAccumulator(Long::max, 0);
    most.accumulate(9007199254740993L);
    assertEquals("9007199254740993", Json.write(most));
    assertEquals("1234567890123456789", Json.write(new BigDecimal("1234567890123456789.00")));
    assertEquals("1000000000000000", Json.write(new BigDecimal("1E+15")));
    assertEquals("1.5", Json.write(new BigDecimal("1.50")));
    assertEquals("0", Json.write(new BigDecimal("0.0")));
    assertEquals("1E+1000", Json.write(new BigDecimal("1E+1000")));
    assertEquals(1000, Json.write(new BigDecimal("1E+999")).length());
    assertEquals("2", Json.write(2.0));
    assertEquals("2.5", Json.write(2.5));
    assertEquals("1.0E15", Json.write(1e15));
    assertEquals("null", Json.write(Double.NaN));
    assertEquals("null", Json.write(Double.POSITIVE_INFINITY));
    assertEquals("\"a\"", Json.write("a"));
    assertEquals("\"c\"", Json.write('c'));
    assertEquals("\"RED\"", Json.write(Colour.RED));
    assertEquals("1", Json.write(Optional.of(1)));
    assertEquals("null", Json.write(Optional.empty()));
    assertEquals("true", Json.write(new AtomicBoolean(true)));
    assertEquals("[1]", Json.write(new AtomicReference<>(List.of(1))));
    assertEquals("null", Json.write(new AtomicReference<>()));
    assertEquals("[1,2]", Json.write(Set.of(2, 1)));
    assertEquals("[1,2,3]", Json.write(new java.util.LinkedHashSet<>(List.of(3, 1, 2))));
    assertEquals("[2,1]", Json.write(List.of(2, 1)));
    assertEquals("[1,2]", Json.write(new int[] {1, 2}));
    assertEquals("[]", Json.write(List.of()));
    Map<Object, Object> m = new LinkedHashMap<>();
    m.put("a", 1);
    m.put(2, true);
    m.put(Colour.RED, List.of(1, 2));
    assertEquals("{\"a\":1,\"2\":true,\"RED\":[1,2],\"[1,2]\":null}", Json.write(withKey(m, List.of(1, 2))));
    assertEquals("{\"x\":1,\"y\":2}", Json.write(new Point(1, 2)));
    assertEquals("{\"x\":3}", Json.write(io.github.huyz0.qedo.other.Hidden.point(3)));
    assertEquals("{\"x\":null}", Json.write(new Broken(1)));
    assertEquals("\"" + Thread.State.NEW + "\"", Json.write(Thread.State.NEW));
    assertEquals("\"q\\\"\\\\\\n\\r\\t\\u0001é\"", Json.write("q\"\\\n\r\t\u0001é"));
    Object plain = new Object() {
      @Override
      public String toString() {
        return "thing";
      }
    };
    assertEquals("\"thing\"", Json.write(plain));
  }

  private static Map<Object, Object> withKey(Map<Object, Object> m, Object k) {
    m.put(k, null);
    return m;
  }

  @Test
  void parsesJson() {
    Object v = Json.parse(" {\"a\": [1, -2, 3.5, 1e2, true, false, null], \"b\": {\"c\": \"x\\\"\\\\\\/\\b\\f\\n\\r\\t\\u00e9\"}, \"e\": {}, \"f\": []} ");
    Map<String, Object> want = new LinkedHashMap<>();
    want.put("a", Arrays.asList(1L, -2L, 3.5, 100.0, true, false, null));
    want.put("b", Map.of("c", "x\"\\/\b\f\n\r\té"));
    want.put("e", Map.of());
    want.put("f", List.of());
    assertEquals(want, v);
    assertEquals(1e20, Json.parse("99999999999999999999"));
    assertEquals(0L, Json.parse("-0"));
    assertEquals(100.0, Json.parse("1e+2"));
    Map<String, Object> spaced = new LinkedHashMap<>();
    spaced.put("a", Arrays.asList(1L, List.of(), Map.of()));
    spaced.put("b", true);
    assertEquals(spaced, Json.parse("{ \"a\" : [ 1 , [ ] , { } ] , \"b\" : true }"));
    assertEquals(new TreeMap<>(Map.of("a", 1L)), new TreeMap<>((Map<?, ?>) Json.parse("{\"a\":1}")));
  }

  @Test
  void rejectsBadJson() {
    for (String bad : List.of("", "{", "{1:2}", "{\"a\" 1}", "{\"a\":1 \"b\":2}", "[1 2]", "[1,",
        "tru", "x", "1 2", "\"abc", "\"a\\", "\"\\q\"", "\"\\u12\"", "\"\\uZZZZ\"", "01", "1.", "-")) {
      assertThrows(IllegalArgumentException.class, () -> Json.parse(bad), bad);
    }
    IllegalArgumentException e =
        assertThrows(IllegalArgumentException.class, () -> Json.parse("[".repeat(300)));
    assertTrue(e.getMessage().contains("deeply"), e.getMessage());
    String ok = "[".repeat(257) + "]".repeat(257);
    assertTrue(Json.parse(ok) instanceof List<?>);
    assertThrows(IllegalArgumentException.class, () -> Json.parse("[".repeat(258) + "]".repeat(258)));
    String objects = "{\"a\":".repeat(256) + "1" + "}".repeat(256);
    assertTrue(Json.parse(objects) instanceof Map<?, ?>);
    assertThrows(IllegalArgumentException.class, () -> Json.parse("{\"a\":".repeat(257) + "1" + "}".repeat(257)));
    IllegalArgumentException cut =
        assertThrows(IllegalArgumentException.class, () -> Json.parse("\"\\u0041"));
    assertTrue(cut.getMessage().contains("unterminated"), cut.getMessage());
  }
}
