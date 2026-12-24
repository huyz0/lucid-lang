# Qedo for Java and Kotlin

`qedo-trace` (package `io.github.huyz0.qedo`, Java 17) checks real JVM code against a Qedo model (§8.5 of the spec):

- **Trace checking.** Log a step event wherever the code takes a step the model has, then run `qedo verify model.qed app.log`.
- **Generated tests.** `qedo tests model.qed -o src/test/resources/tests.json` writes test cases; `QedoTests.dynamicTests` turns them into JUnit 5 dynamic tests.

## Logging steps

```kotlin
val tracer = Tracer(Sinks.slf4j(LoggerFactory.getLogger("qedo")))

tracer.step("transfer").actor("Teller", 1).set("alice", alice).set("bob", bob).emit()
```

Emit the event after the step's last write and before releasing the lock that protects the state. Later, two events can swap: a correct run may fail, and a mistake may pass. Create one tracer per run and share it: two tracers give equal numbers, which `qedo verify` refuses.

The SLF4J sink logs each event with a `qedo` key-value pair; with a JSON encoder (logstash-logback-encoder, Log4j2 JsonTemplateLayout) it lands in your normal logs. `Sinks.jsonLines(out)` and `Sinks.memory()` need no logger. Sets, maps, lists, records and enums encode as the model's values. SLF4J and JUnit are optional dependencies.

## Running generated tests

```kotlin
class BankAdapter(private val bank: Bank) : Adapter {
    override fun reset(init: Step) { /* put the code in init.state() */ }
    override fun run(step: Step) { /* take the step; throw if the code refuses it */ }
    override fun observe(): Map<String, Any?> = mapOf("alice" to bank.alice, "bob" to bank.bob)
}

@TestFactory
fun model() = QedoTests.dynamicTests(TestFile.load(Path.of("src/test/resources/tests.json"))) { BankAdapter(Bank()) }
```

One command writes the cases and the adapter, then runs the tests ([how it works](../../skills/qedo/references/conformance.md#one-command-from-model-to-result)):

```sh
mkdir -p src/test/resources src/test/java/bank
qedo tests --negative src/main/java/bank/Bank.java -o src/test/resources/tests.json \
  --bind src/test/java/bank/JavaBankBinding.java -- ./gradlew test --rerun
```

Gradle skips tests when no file that it knows has changed. `--rerun`, directly after `test`, always runs them. If the project uses the configuration cache, also add `--no-configuration-cache`. Keep the cases in `src/test/resources`, so that a plain `./gradlew test` also sees when they change.

`Runner.run(file) { ... }` returns a `Report` instead, for other test frameworks.

`examples/bank-kotlin` checks a correct bank, one with a lost update and one with an off-by-one guard. Build with `gradle check` (needs Gradle 8); the example's tests need the `qedo` command in `QEDO`.
