package io.github.huyz0.qedo;

import java.lang.reflect.Array;
import java.lang.reflect.RecordComponent;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;
import java.util.concurrent.atomic.LongAccumulator;
import java.util.concurrent.atomic.LongAdder;

/**
 * A small JSON writer and reader, so the library has no dependencies.
 *
 * <p>Parsed values are {@code null}, {@link Boolean}, {@link Long}, {@link Double},
 * {@link String}, {@link List} and {@link Map} (insertion order kept).
 */
public final class Json {
  private Json() {}

  /**
   * Writes a value from code as the JSON Qedo reads (§8.5 of the spec): a {@link Set} becomes
   * an array in a stable order, a {@link Map} an object (keys that are not strings are written as
   * their JSON text), an enum its name, a record an object, an {@link Optional} its value or
   * {@code null}, and an {@link AtomicReference} or {@link AtomicBoolean} what it holds. Values
   * of other classes are written with {@code toString()} as a string.
   */
  public static String write(Object value) {
    StringBuilder out = new StringBuilder();
    write(out, value);
    return out.toString();
  }

  static void write(StringBuilder out, Object v) {
    if (v == null) {
      out.append("null");
    } else if (v instanceof RawJson raw) {
      out.append(raw.text());
    } else if (v instanceof Boolean || v instanceof Integer || v instanceof Long
        || v instanceof Short || v instanceof Byte || v instanceof BigInteger
        || v instanceof AtomicInteger || v instanceof AtomicLong || v instanceof LongAdder
        || v instanceof LongAccumulator) {
      out.append(v);
    } else if (v instanceof AtomicBoolean b) {
      out.append(b.get());
    } else if (v instanceof AtomicReference<?> r) {
      write(out, r.get());
    } else if (v instanceof BigDecimal d) {
      // As a whole number if it is one: 1E+15 is 1000000000000000.
      BigDecimal shortest = d.stripTrailingZeros();
      boolean whole = shortest.scale() <= 0 && shortest.scale() > -1000;
      out.append(whole ? shortest.toPlainString() : shortest.toString());
    } else if (v instanceof Number n) {
      double d = n.doubleValue();
      if (d == Math.rint(d) && !Double.isInfinite(d) && Math.abs(d) < 1e15) {
        out.append((long) d);
      } else if (Double.isFinite(d)) {
        out.append(d);
      } else {
        out.append("null");
      }
    } else if (v instanceof CharSequence || v instanceof Character) {
      string(out, v.toString());
    } else if (v instanceof Enum<?> e) {
      string(out, e.name());
    } else if (v instanceof Optional<?> o) {
      write(out, o.orElse(null));
    } else if (v instanceof Set<?> s) {
      List<String> items = new ArrayList<>();
      for (Object x : s) {
        items.add(write(x));
      }
      items.sort(null);
      out.append('[').append(String.join(",", items)).append(']');
    } else if (v instanceof Collection<?> c) {
      array(out, c);
    } else if (v.getClass().isArray()) {
      List<Object> items = new ArrayList<>();
      for (int i = 0; i < Array.getLength(v); i++) {
        items.add(Array.get(v, i));
      }
      array(out, items);
    } else if (v instanceof Map<?, ?> m) {
      out.append('{');
      boolean first = true;
      for (Map.Entry<?, ?> e : m.entrySet()) {
        if (!first) {
          out.append(',');
        }
        first = false;
        Object k = e.getKey();
        string(out, k instanceof CharSequence || k instanceof Enum<?> ? keyName(k) : write(k));
        out.append(':');
        write(out, e.getValue());
      }
      out.append('}');
    } else if (v.getClass().isRecord()) {
      Map<String, Object> fields = new LinkedHashMap<>();
      for (RecordComponent c : v.getClass().getRecordComponents()) {
        try {
          c.getAccessor().setAccessible(true);
          fields.put(c.getName(), c.getAccessor().invoke(v));
        } catch (ReflectiveOperationException | RuntimeException e) {
          fields.put(c.getName(), null);
        }
      }
      write(out, fields);
    } else {
      string(out, v.toString());
    }
  }

  private static String keyName(Object k) {
    return k instanceof Enum<?> e ? e.name() : k.toString();
  }

  private static void array(StringBuilder out, Iterable<?> items) {
    out.append('[');
    boolean first = true;
    for (Object x : items) {
      if (!first) {
        out.append(',');
      }
      first = false;
      write(out, x);
    }
    out.append(']');
  }

  static void string(StringBuilder out, String s) {
    out.append('"');
    for (int i = 0; i < s.length(); i++) {
      char c = s.charAt(i);
      switch (c) {
        case '"' -> out.append("\\\"");
        case '\\' -> out.append("\\\\");
        case '\n' -> out.append("\\n");
        case '\r' -> out.append("\\r");
        case '\t' -> out.append("\\t");
        default -> {
          if (c < 0x20) {
            out.append(String.format("\\u%04x", (int) c));
          } else {
            out.append(c);
          }
        }
      }
    }
    out.append('"');
  }

  /** JSON text inserted as it is. */
  record RawJson(String text) {}

  /** Parses JSON text. */
  public static Object parse(String text) {
    Parser p = new Parser(text);
    Object v = p.value(0);
    p.ws();
    if (p.i != text.length()) {
      throw p.error("unexpected text after the value");
    }
    return v;
  }

  private static final class Parser {
    private final String s;
    private int i;

    Parser(String s) {
      this.s = s;
    }

    IllegalArgumentException error(String what) {
      return new IllegalArgumentException(what + " at character " + i);
    }

    void ws() {
      while (i < s.length() && " \t\r\n".indexOf(s.charAt(i)) >= 0) {
        i++;
      }
    }

    boolean eat(char c) {
      if (i < s.length() && s.charAt(i) == c) {
        i++;
        return true;
      }
      return false;
    }

    Object value(int depth) {
      if (depth > 256) {
        throw error("nested too deeply");
      }
      ws();
      if (i >= s.length()) {
        throw error("expected a JSON value");
      }
      char c = s.charAt(i);
      if (c == '{') {
        i++;
        Map<String, Object> m = new LinkedHashMap<>();
        ws();
        if (eat('}')) {
          return m;
        }
        do {
          ws();
          if (i >= s.length() || s.charAt(i) != '"') {
            throw error("expected a key");
          }
          String k = string();
          ws();
          if (!eat(':')) {
            throw error("expected ':'");
          }
          m.put(k, value(depth + 1));
          ws();
        } while (eat(','));
        if (!eat('}')) {
          throw error("expected ',' or '}'");
        }
        return m;
      }
      if (c == '[') {
        i++;
        List<Object> l = new ArrayList<>();
        ws();
        if (eat(']')) {
          return l;
        }
        do {
          l.add(value(depth + 1));
          ws();
        } while (eat(','));
        if (!eat(']')) {
          throw error("expected ',' or ']'");
        }
        return l;
      }
      if (c == '"') {
        return string();
      }
      if (s.startsWith("true", i)) {
        i += 4;
        return true;
      }
      if (s.startsWith("false", i)) {
        i += 5;
        return false;
      }
      if (s.startsWith("null", i)) {
        i += 4;
        return null;
      }
      return number();
    }

    Object number() {
      int start = i;
      while (i < s.length() && "+-0123456789.eE".indexOf(s.charAt(i)) >= 0) {
        i++;
      }
      String t = s.substring(start, i);
      try {
        if (t.matches("-?(0|[1-9][0-9]*)")) {
          return Long.parseLong(t);
        }
        if (t.matches("-?(0|[1-9][0-9]*)(\\.[0-9]+)?([eE][+-]?[0-9]+)?")) {
          double d = Double.parseDouble(t);
          // 9.99999999999999999999 is not 10. A double writes its large numbers with an E.
          boolean rounded = d == Math.rint(d) && t.matches("[^eE]*")
              && new BigDecimal(d).compareTo(new BigDecimal(t)) != 0;
          return rounded ? (Number) new BigDecimal(t) : (Number) d;
        }
      } catch (NumberFormatException e) {
        return Double.parseDouble(t);
      }
      i = start;
      throw error("expected a JSON value");
    }

    String string() {
      i++;
      StringBuilder out = new StringBuilder();
      while (true) {
        if (i >= s.length()) {
          throw error("unterminated string");
        }
        char c = s.charAt(i++);
        if (c == '"') {
          return out.toString();
        }
        if (c != '\\') {
          out.append(c);
          continue;
        }
        if (i >= s.length()) {
          throw error("unterminated string");
        }
        char e = s.charAt(i++);
        switch (e) {
          case '"', '\\', '/' -> out.append(e);
          case 'b' -> out.append('\b');
          case 'f' -> out.append('\f');
          case 'n' -> out.append('\n');
          case 'r' -> out.append('\r');
          case 't' -> out.append('\t');
          case 'u' -> {
            if (i + 4 > s.length()) {
              throw error("bad \\u escape");
            }
            try {
              out.append((char) Integer.parseInt(s.substring(i, i + 4), 16));
            } catch (NumberFormatException x) {
              throw error("bad \\u escape");
            }
            i += 4;
          }
          default -> throw error("bad escape");
        }
      }
    }
  }
}
