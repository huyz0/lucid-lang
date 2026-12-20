# Lucid for Java and Kotlin

`lucid-trace` (package `io.github.huyz0.lucid`, Java 17) checks real JVM code against a Lucid model (§8.5 of the spec):

- **Trace checking.** Log a step event wherever the code takes a step the model has, then run `lucid verify model.lucid app.log`.
- **Generated tests.** `lucid tests model.lucid -o tests.json` writes test cases; `LucidTests.dynamicTests` turns them into JUnit 5 dynamic tests.

## Logging steps

```kotlin
val tracer = Tracer(Sinks.slf4j(LoggerFactory.getLogger("lucid")))

tracer.step("transfer").actor("Teller", 1).set("alice", alice).set("bob", bob).emit()
```

The SLF4J sink logs each event with a `lucid` key-value pair; with a JSON encoder (logstash-logback-encoder, Log4j2 JsonTemplateLayout) it lands in your normal logs. `Sinks.jsonLines(out)` and `Sinks.memory()` need no logger. Sets, maps, lists, records and enums encode as the model's values. SLF4J and JUnit are optional dependencies.

## Running generated tests

```kotlin
class BankAdapter(private val bank: Bank) : Adapter {
    override fun reset(init: Step) { /* put the code in init.state() */ }
    override fun run(step: Step) { /* take the step; throw if the code refuses it */ }
    override fun observe(): Map<String, Any?> = mapOf("alice" to bank.alice, "bob" to bank.bob)
}

@TestFactory
fun model() = LucidTests.dynamicTests(TestFile.load(Path.of("tests.json"))) { BankAdapter(Bank()) }
```

`Runner.run(file) { ... }` returns a `Report` instead, for other test frameworks.

`examples/bank-kotlin` checks a correct bank, one with a lost update and one with an off-by-one guard. Build with `gradle check` (needs Gradle 8); the example's tests need the `lucid` command in `LUCID`.
