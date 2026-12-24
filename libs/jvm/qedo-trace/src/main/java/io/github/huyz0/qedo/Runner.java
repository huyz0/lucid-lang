package io.github.huyz0.qedo;

import java.math.BigDecimal;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.TreeMap;
import java.util.function.Function;
import java.util.function.Supplier;

/** Runs generated tests against real code. */
public final class Runner {
  private Runner() {}

  /** Runs every test with a fresh adapter. */
  public static Report run(TestFile file, Supplier<? extends Adapter> newAdapter) {
    return run(file, newAdapter, null);
  }

  /**
   * Like {@link #run(TestFile, Supplier)}, and if {@code record} is not null also writes each
   * observed state as a step event through the tracer it gives for each test (one run per test),
   * so {@code qedo verify} can check runs whose steps were open.
   */
  public static Report run(
      TestFile file, Supplier<? extends Adapter> newAdapter, Function<String, Tracer> record) {
    List<Report.Result> results = new ArrayList<>();
    for (TestFile.TestCase t : file.tests()) {
      results.add(new Report.Result(t.name(), runTest(file, t, newAdapter.get(), record)));
    }
    return new Report(results);
  }

  /** Runs one test; returns its first difference, or null. */
  public static String runTest(
      TestFile file, TestFile.TestCase t, Adapter a, Function<String, Tracer> record) {
    return runTest(file, t, a, record, System.getenv("QEDO_RECEIPT"));
  }

  static String runTest(
      TestFile file,
      TestFile.TestCase t,
      Adapter a,
      Function<String, Tracer> record,
      String receipt) {
    String failure = firstDifference(file, t, a, record);
    if (failure == null) {
      Receipt.passed(receipt, file, t.name());
    }
    return failure;
  }

  private static String firstDifference(
      TestFile file, TestFile.TestCase t, Adapter a, Function<String, Tracer> record) {
    Tracer tracer = record == null ? null : record.apply(t.name());
    Step init = t.steps().get(0);
    a.reset(init);
    Map<String, Object> seen = a.observe();
    emit(tracer, init, seen);
    String d = compare(file.types(), init, seen);
    if (d != null) {
      return "initial state: " + d;
    }
    for (int i = 1; i < t.steps().size(); i++) {
      Step step = t.steps().get(i);
      String what = "step " + i + " (" + step.describe() + ")";
      try {
        a.run(step);
      } catch (Exception e) {
        return what + (step.refuse() ? ": refusal check failed: " : ": the code refused it: ") + e.getMessage();
      }
      seen = a.observe();
      emit(tracer, step, seen);
      d = compare(file.types(), step, seen);
      if (d != null) {
        String open =
            step.open() ? " (the model allows other outcomes here; make the code take this one)" : "";
        return what + ": " + d + open;
      }
    }
    return null;
  }

  private static void emit(Tracer tracer, Step step, Map<String, Object> seen) {
    if (tracer == null || step.refuse()) {
      return;
    }
    Tracer.Event e = step.init() ? tracer.init() : tracer.step(step.step());
    if (step.actor() != null) {
      if (step.id() == null) {
        e.actor(step.actor());
      } else {
        e.actor(step.actor(), step.id());
      }
    }
    new TreeMap<>(seen).forEach(e::set);
    e.emit();
  }

  private static String compare(Map<String, Object> types, Step step, Map<String, Object> seen) {
    for (Map.Entry<String, Object> kv : new TreeMap<>(seen).entrySet()) {
      String k = kv.getKey();
      if (!step.state().containsKey(k)) {
        return "the code reports `" + k + "`, which the model does not have";
      }
      Object want = step.state().get(k);
      Object got = Json.parse(Json.write(kv.getValue()));
      if (!same(types.get(k), want, got)) {
        return "expected " + k + " = " + Json.write(want) + ", the code has " + Json.write(got);
      }
    }
    return null;
  }

  /** Equal as parsed JSON values of a type from a test file: sets in any order but with each value once, numbers by value. */
  public static boolean same(Object type, Object a, Object b) {
    Map<?, ?> t = type instanceof Map<?, ?> m ? m : Map.of();
    if (a instanceof Number x && b instanceof Number y) {
      // A double cannot hold every long, and a decimal no infinity.
      return x.doubleValue() == y.doubleValue()
          && (Double.isInfinite(x.doubleValue()) || exact(x).compareTo(exact(y)) == 0);
    }
    if (t.containsKey("set")) {
      return a instanceof List<?> xs && b instanceof List<?> ys
          // The model has each value once, so code that has one twice is wrong.
          && xs.size() == ys.size() && within(t.get("set"), xs, ys) && within(t.get("set"), ys, xs);
    }
    if (t.get("map") instanceof List<?> kv && kv.size() == 2
        && a instanceof Map<?, ?> xs && b instanceof Map<?, ?> ys) {
      return sameFields(xs, ys, k -> kv.get(1));
    }
    if (t.get("variant") instanceof Map<?, ?> vt && a instanceof Map<?, ?> xs) {
      if (!(b instanceof Map<?, ?> ys) || xs.size() != 1 || ys.size() != 1) {
        return false;
      }
      Object name = xs.keySet().iterator().next();
      return ys.containsKey(name)
          && same(Map.of("record", vt.containsKey(name) ? vt.get(name) : Map.of()), xs.get(name), ys.get(name));
    }
    if (t.containsKey("optional")) {
      if (a == null || b == null) {
        return a == b;
      }
      return same(t.get("optional"), a, b);
    }
    if (a instanceof List<?> xs && b instanceof List<?> ys) {
      if (xs.size() != ys.size()) {
        return false;
      }
      List<?> tuple = t.get("tuple") instanceof List<?> l ? l : List.of();
      for (int i = 0; i < xs.size(); i++) {
        Object elem = i < tuple.size() ? tuple.get(i) : t.get("list");
        if (!same(elem, xs.get(i), ys.get(i))) {
          return false;
        }
      }
      return true;
    }
    if (a instanceof Map<?, ?> xs && b instanceof Map<?, ?> ys) {
      Map<?, ?> fields = t.get("record") instanceof Map<?, ?> f ? f : Map.of();
      return sameFields(xs, ys, fields::get);
    }
    return Objects.equals(a, b);
  }

  private static boolean within(Object elem, List<?> xs, List<?> ys) {
    return xs.stream().allMatch(x -> ys.stream().anyMatch(y -> same(elem, x, y)));
  }

  private static BigDecimal exact(Number n) {
    return n instanceof Double d ? new BigDecimal(d) : new BigDecimal(n.toString());
  }

  private static boolean sameFields(Map<?, ?> xs, Map<?, ?> ys, Function<Object, Object> typeOf) {
    if (xs.size() != ys.size()) {
      return false;
    }
    for (Map.Entry<?, ?> e : xs.entrySet()) {
      if (!ys.containsKey(e.getKey()) || !same(typeOf.apply(e.getKey()), e.getValue(), ys.get(e.getKey()))) {
        return false;
      }
    }
    return true;
  }
}
