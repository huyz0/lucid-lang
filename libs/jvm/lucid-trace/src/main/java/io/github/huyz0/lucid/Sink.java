package io.github.huyz0.lucid;

/**
 * Where step events go. Each event is the JSON text of the object stored under {@code lucid} in a
 * log record. A lambda can be a sink, for example one that adds an OpenTelemetry span event:
 * {@code json -> Span.current().addEvent("lucid step", Attributes.of(stringKey("lucid"), json))}.
 */
@FunctionalInterface
public interface Sink {
  void emit(String eventJson);
}
