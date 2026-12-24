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

## Finding a race

`Explore` runs calls that happen at the same time in every order, and checks each run against the model:

```kotlin
@Test
fun noRace() {
    Explore.explore("bank.qed") { tracer ->
        val bank = Bank(tracer) // logs its steps with the tracer
        Explore.Calls { mapOf("alice" to bank.alice, "bob" to bank.bob) }
            .call("Teller 1") { bank.transfer(1) }
            .call("Teller 2") { bank.transfer(2) }
    }
}
```

In the code, call `tracer.checkpoint(id)` where another thread may come in between, outside any lock. Between two checkpoints a call runs alone, so a race shows only if a checkpoint is where it happens. `Explore` ignores the number, so any will do. With another tracer a checkpoint does nothing.

A `call` takes one step of the model if it returns `true`, and none if it returns `false`. For a call that takes several, use `steps` and return how many. The function given to `Calls` returns every variable of the model. One that it leaves out is checked only where a step logs it.

The test fails with one order that breaks the model and the steps up to there. It also fails if it could not try the orders or trust the logs: a call that succeeded without logging its step, a checkpoint inside a lock, more than `max` orders (1000), no checkpoint at all. It does not check whether a call that was refused should have been allowed.

The code must do the same each time: it cannot depend on clocks, random numbers or anything that outlives one order, such as a static field.

Calls that wait for each other, such as a producer and a consumer of a queue, cannot be explored, and threads that the code starts itself must not reach a checkpoint. This includes coroutines that change to another thread. Both fail the test with a message. A call must wait for the threads it starts: one that goes on after the calls returned may be missed.

Only one call runs at a time, so `Explore` cannot find a data race, such as a missing `volatile`. Test for those with a tool such as [jcstress](https://github.com/openjdk/jcstress).

A failure names an order to run alone: `Explore.explore("bank.qed", Explore.Options().only("1,2,2,1")) { … }`. Remove `only` when the race is fixed. `explore` prints how many orders ran and which calls were refused. It needs the `qedo` command on the `PATH` or in `QEDO`.

Gradle skips tests when no file that it knows has changed. It also leaves out the message of a failure and what a test prints. For races, change this in `build.gradle.kts`:

```kotlin
tasks.test {
    inputs.file("bank.qed") // run again when the model changes
    testLogging {
        showStandardStreams = true
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}
```

Gradle still sees no change after a new `qedo`, or in a model that yours imports: then run `./gradlew test --rerun`.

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

`examples/bank-kotlin` checks a correct bank, one with a lost update and one with an off-by-one guard. Build with `gradle check`, on Java 17 or newer and Gradle 8.5 or newer. A newer Java can need a newer Gradle: Java 25 needs 9.1. The example's tests need the `qedo` command in `QEDO`.
