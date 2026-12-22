package io.github.huyz0.qedo;

/**
 * Where step events go. Each event is the JSON text of the object stored under {@code qedo} in a
 * log record. A lambda can be a sink, for example one that adds an OpenTelemetry span event:
 * {@code json -> Span.current().addEvent("qedo step", Attributes.of(stringKey("qedo"), json))}.
 */
@FunctionalInterface
public interface Sink {
  void emit(String eventJson);
}
