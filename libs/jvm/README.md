# Qedo for Java and Kotlin

`qedo-trace`, with the package `io.github.huyz0.qedo`, connects a program in Java or Kotlin with a [Qedo](https://huyz0.github.io/qedo/) model. It has three parts:

| You want to… | Use |
| --- | --- |
| compare what your program really did with the model | [`Tracer`](#logging-steps), and then `qedo verify` |
| find mistakes that show only when the timing is bad | [`Explore`](#finding-a-race) |
| run the tests that Qedo writes from the model | [an adapter](#running-generated-tests), and `qedo tests` |

The examples are about a jar of cookies. If this is new to you, the lessons
[Generate tests](https://huyz0.github.io/qedo/docs/connect/generate-tests/) and [Check real runs from logs](https://huyz0.github.io/qedo/docs/connect/logs/) do all of it
step by step. [Checking real code](https://huyz0.github.io/qedo/docs/real-code/) explains the events, the options and the answers. They are the same in every language.

## Add it to your project

It needs Java 17 or newer, and Gradle 8.5 or newer. Java 25 needs Gradle 9.1. Clone the repository beside your project:

```sh
git clone https://github.com/huyz0/qedo ../qedo
```

Add this to `settings.gradle.kts`:

```kotlin
includeBuild("../qedo/libs/jvm")
```

And this to the dependencies in `build.gradle.kts`, beside JUnit 5:

```kotlin
testImplementation("io.github.huyz0.qedo:qedo-trace")
```

If your program itself writes events, write `implementation` in place of `testImplementation`. The tests also need the command `qedo` on your
`PATH`, or its place in the environment variable `QEDO`.

## Logging steps

This jar writes an event each time when a kid takes a cookie:

```java
var diary = new Tracer(Sinks.jsonLines(System.out));
diary.init().set("cookies", 3).set("eaten", 0).emit();

// Inside of take, while the kid has the lock:
cookies--;
eaten++;
diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit();

// When all kids are done:
diary.end().set("cookies", jar.cookies).set("eaten", jar.eaten).emit();
```

In Kotlin these lines are the same, with `val` for `var`, and without `new` and `;`.

| Part | What it does |
| --- | --- |
| `new Tracer(sink)` | makes a tracer, which writes the events and counts them |
| `init()`, `step("take")`, `end()` | begins an event: the start, a step with the name from the model, or the end |
| `actor("Kid", 1)` | says who did it, here `Kid[1]`. For `actor Kid in Names`, write the name. For an actor without copies, write `actor("Grandma")`. |
| `set("cookies", 2)` | adds a value from after the step, with its name in the model |
| `emit()` | writes the event. Without it, nothing happens. |
| `withRun("monday")` | gives a tracer whose events carry the name of a run, if one log holds several |

**Write the event after the last change, and before you let go of the lock.** Later, two events can change places. Then Qedo
complains about a program that is right, or says yes to one that is wrong.

**Make one tracer for each run, and share it between all threads.** Two tracers would use the same numbers, and `qedo verify` refuses such a log.

Then compare the log with the model:

```sh
qedo verify cookie-jar.qed party.log
```

### Where the events go

A **sink** is the place where the tracer writes:

| Sink | Where the events go |
| --- | --- |
| `Sinks.slf4j(logger)` | into your normal log with SLF4J 2. It must write JSON, for example with `logstash-logback-encoder` or the `JsonTemplateLayout` of Log4j2. |
| `Sinks.jsonLines(out)` | one line of JSON for each event, to a file or the screen |
| `Sinks.memory()` | into memory, for a test. `lines()` returns them as a log. |
| a function of your own | to a lambda that takes the event as text. It comes without the name `qedo`, so write `{"qedo": …}` around it. |

Sets, maps, lists, records and enums fit the types of the model. You need SLF4J only for its sink, and JUnit only for the tests.

## Finding a race

A **race** is a mistake that shows only when the timing is bad. `Explore` runs the calls in every order in which they can get in each
other's way, and compares each run with the model:

In Java:

```java title="src/test/java/RaceTest.java"
import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import org.junit.jupiter.api.Test;

class RaceTest {
  static class SharedJar {
    int cookies = 3;
    int eaten = 0;
    final Tracer diary;

    SharedJar(Tracer diary) {
      this.diary = diary;
    }

    boolean take(int kid) {
      diary.checkpoint(kid); // Somebody else may come in here.
      synchronized (this) {
        int seen = cookies;
        if (seen == 0) return false;
        cookies = seen - 1;
        eaten++;
        diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit();
        return true;
      }
    }
  }

  @Test
  void twoKidsAtOnce() {
    Explore.explore("cookie-jar.qed", diary -> {
      var jar = new SharedJar(diary);
      return new Explore.Calls(() -> Map.of("cookies", jar.cookies, "eaten", jar.eaten))
          .call("Kid 1", () -> jar.take(1))
          .call("Kid 2", () -> jar.take(2));
    });
  }
}
```

In Kotlin:

```kotlin title="src/test/kotlin/RaceTest.kt"
import io.github.huyz0.qedo.Explore
import io.github.huyz0.qedo.Tracer
import org.junit.jupiter.api.Test

class RaceTest {
    class SharedJar(val diary: Tracer) {
        var cookies = 3
        var eaten = 0

        fun take(kid: Int): Boolean {
            diary.checkpoint(kid) // Somebody else may come in here.
            synchronized(this) {
                val seen = cookies
                if (seen == 0) return false
                cookies = seen - 1
                eaten++
                diary.step("take").actor("Kid", kid).set("cookies", cookies).set("eaten", eaten).emit()
                return true
            }
        }
    }

    @Test
    fun twoKidsAtOnce() {
        Explore.explore("cookie-jar.qed") { diary ->
            val jar = SharedJar(diary)
            Explore.Calls { mapOf("cookies" to jar.cookies, "eaten" to jar.eaten) }
                .call("Kid 1") { jar.take(1) }
                .call("Kid 2") { jar.take(2) }
        }
    }
}
```

The checkpoint is a line in your own code, here in `take`. It marks a place where another thread may come in. The rest is the test. These are its parts:

| Part | What it is |
| --- | --- |
| `"cookie-jar.qed"` | the model |
| the function | makes a new jar for each order, with the tracer that it gets |
| `Calls` | gets a function that returns every variable of the model. If you leave one out, a mistake in it can stay hidden. |
| `call("Kid 1", …)` | a call that happens at the same time as the others. The model needs a copy of the actor for each. It takes one step if it returns true, and none if it returns false. |
| `steps("Kid 1", …)` | a call that takes several steps. It returns how many. |

Rules for the checkpoints:

- **Between two checkpoints, a call runs alone.** So a race shows only if a checkpoint stands where it happens. If you delete the lock in this example, the test still passes: there is no checkpoint between reading and writing `cookies`.
- Put one between reading a value and writing it, before taking a lock, and around something slow.
- Never put one inside of a lock.
- The number in it is only for you. With another tracer, a checkpoint does nothing.

Rules for the code:

- It must do the same each time. So it cannot depend on the clock, on random numbers, or on anything that is left over from the order before, such as a static field.
- A call cannot wait for another call, such as for something in a queue. Only one runs at a time, so it would wait for ever.
- Threads that a call starts must end before the call does, and must not come to a checkpoint. This includes coroutines that change to another thread.

### When it fails

A failure shows one order, such as `1,2,2,1`, and the steps up to the mistake. To run only this order again, write `new Explore.Options().only("1,2,2,1")` as the second argument, in Kotlin without `new`.
Remove that when the race is gone.

The test also fails if it could not be sure: a call took a step without an event, a checkpoint stood inside of a lock,
no call came to a checkpoint, or there were more than 1000 orders. It does not find a call that got a no although the model allows
it. For that, use [generated tests](#running-generated-tests).

These are all options:

| Option | What it does |
| --- | --- |
| `.only("1,2,2,1")` | runs one order |
| `.max(5000)` | allows more orders than 1000 |
| `.sample(200)` | tries 200 random orders instead of all, for tests with very many |
| `.seed(7)` | chooses other random orders |
| `.timeout(Duration.ofMinutes(1))` | how long a call may take between two checkpoints. Without it, 10 seconds. |
| `.model("Jar")` | chooses a model, if the file has several |

`explore` prints how many orders ran, and which calls got a no. Gradle hides this, and also the message of a failure. And it does not run
tests again if no file that it knows has changed. For races, change this in `build.gradle.kts`:

```kotlin
tasks.test {
    inputs.file("cookie-jar.qed") // run again when the model changes
    testLogging {
        showStandardStreams = true
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}
```

After a new version of `qedo`, or a change to a model that yours imports, Gradle still sees no change. Then run `./gradlew test --rerun`.

`Explore` runs one call at a time. So it cannot find a missing `volatile`. For that, use a tool such as
[jcstress](https://github.com/openjdk/jcstress).

## Running generated tests

Qedo writes the tests into a file:

```sh
mkdir -p src/test/resources
qedo tests --negative cookie-jar.qed -o src/test/resources/tests.json
```

An **adapter** tells them how to use your code. [`qedo bind`](https://huyz0.github.io/qedo/docs/connect/bind/) can write it for you. This one is written by hand, in the folder `src/test/java` or `src/test/kotlin`:

In Java:

```java title="src/test/java/OwnAdapterTest.java"
import io.github.huyz0.qedo.Adapter;
import io.github.huyz0.qedo.QedoTests;
import io.github.huyz0.qedo.Step;
import io.github.huyz0.qedo.TestFile;
import java.nio.file.Path;
import java.util.Map;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;

class OwnAdapterTest {
  static class OwnAdapter implements Adapter {
    private final Jar jar = new Jar();

    /** Nothing to do: a new jar is always full, as in the model. */
    @Override
    public void reset(Step first) {}

    /** Lets a kid take a cookie, and compares the answer with the one that the test wants. */
    @Override
    public void run(Step step) {
      if (!step.step().equals("take")) throw new IllegalStateException("the jar has no " + step.step());
      boolean got = jar.take(step.intId());
      boolean want = !step.refuse();
      if (got != want) throw new IllegalStateException("the jar said " + got + ", the model says " + want);
    }

    /** Looks into the jar. */
    @Override
    public Map<String, Object> observe() {
      return Map.of("cookies", jar.getCookies(), "eaten", jar.getEaten());
    }
  }

  @TestFactory
  Stream<DynamicTest> ownAdapter() throws Exception {
    var file = TestFile.load(Path.of("src/test/resources/tests.json"));
    return QedoTests.dynamicTests(file, OwnAdapter::new);
  }
}
```

In Kotlin:

```kotlin title="src/test/kotlin/OwnAdapterTest.kt"
import io.github.huyz0.qedo.Adapter
import io.github.huyz0.qedo.QedoTests
import io.github.huyz0.qedo.Step
import io.github.huyz0.qedo.TestFile
import org.junit.jupiter.api.TestFactory
import java.nio.file.Path

class OwnAdapterTest {
    class OwnAdapter : Adapter {
        private val jar = Jar()

        /** Nothing to do: a new jar is always full, as in the model. */
        override fun reset(first: Step) {}

        /** Lets a kid take a cookie, and compares the answer with the one that the test wants. */
        override fun run(step: Step) {
            check(step.step() == "take") { "the jar has no ${step.step()}" }
            val got = jar.take(step.intId())
            val want = !step.refuse()
            check(got == want) { "the jar said $got, the model says $want" }
        }

        /** Looks into the jar. */
        override fun observe(): Map<String, Any?> =
            mapOf("cookies" to jar.cookies, "eaten" to jar.eaten)
    }

    @TestFactory
    fun ownAdapter() =
        QedoTests.dynamicTests(TestFile.load(Path.of("src/test/resources/tests.json"))) { OwnAdapter() }
}
```

| Part | What it does |
| --- | --- |
| `reset` | puts your code into the state in which the test starts |
| `run` | lets your code take one step. It throws an exception if your code did not give the answer that the test wants. |
| `observe` | returns the values, with their names in the model. Values that you leave out are not compared. |
| `TestFile.load`, `QedoTests.dynamicTests` | read the file, and make a test of JUnit 5 from each |

What a test gives to `run` is a step:

| Part of the step | What it holds |
| --- | --- |
| `step.step()` | the name of the action, here `take` |
| `step.actor()` | the name of the actor, here `Kid` |
| `step.intId()` | the number of the copy: 1 or 2. For `actor Kid in Names` it is 0. Use `step.id()` there, which returns the name. |
| `step.arg("n")` | what stands in the parentheses of the action. A `take(n: 1..2)` has an `n`. |
| `step.state()` | all values that the model has after this step |
| `step.refuse()` | true if your code must say no here. These steps come from `--negative`. |
| `step.open()` | true if the model allows several results here. Make your code take the one in the test. |
| `step.who()` | who it is, as the model writes it: `Kid[1]` |

Each test gets a new adapter, so that it starts with a new jar. For another test framework than JUnit 5, `Runner.run` returns a report.

Whole numbers in `state()` and from `arg` are of the type `Long`. In Java write `((Number) step.arg("n")).intValue()`, and in Kotlin
`(step.arg("n") as Number).toInt()`. A `reset` that fills the jar reads `first.state().get("cookies")` in the same way.

If a step is `open` and your code takes another result, its test fails with `the model allows other outcomes here`, although the code may be right. For such code, [log the steps](#logging-steps) and let `qedo verify` compare.

The third argument of `Runner.run` also writes the values of your code in each test into a log. A wrong yes or no is not in that log, only in the result of the test.

If a test fails, it names the step and the difference:

```text
step 1 (Kid[1] take): expected cookies = 2, the code has 3
```

### Everything in one command

This writes the tests and the adapter, and then runs them. [One command from model to result](https://huyz0.github.io/qedo/docs/real-code/#one-command-from-model-to-result) explains it.
You also need [one small test](https://huyz0.github.io/qedo/docs/connect/generate-tests/#run-them) that uses the new adapter.

```sh
mkdir -p src/test/resources
qedo tests --negative cookie-jar.qed -o src/test/resources/tests.json \
  --bind src/test/java/JavaJarBinding.java -- ./gradlew test --rerun
```

For Kotlin, the adapter is `src/test/kotlin/KotlinJarBinding.kt`. Write `--rerun` directly after `test`, or Gradle skips tests that passed before. If
your project uses the configuration cache, also add `--no-configuration-cache`. Keep the tests in `src/test/resources`, so that a plain
`./gradlew test` also sees when they change.

## Examples

- [`examples/cookie-jar/java`](../../examples/cookie-jar/java) and [`examples/cookie-jar/kotlin`](../../examples/cookie-jar/kotlin) have the code on this page.
- [`examples/bank-kotlin`](examples/bank-kotlin) checks a bank that is right, one with a race that a log shows, and one with a wrong comparison that the generated tests find. Build it with `gradle check`. Its tests need the command `qedo` in `QEDO`.
