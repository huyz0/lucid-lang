---
slug: /workflows/start-from-code
sidebar_label: Start from code you have
---

# Start from code you have

**Use this when** the code exists already, and you want to know whether it is right. Perhaps something went wrong and nobody knows why.

**You get** a small model of the part that matters, and a check that the code follows it.

Don’t model the whole program. Choose one thing that worries you.

## The steps

1. **Choose one small thing** that is shared or can fail halfway: one class, one table, one kind of message.

2. **Read the code and ask three questions:**

   | Ask                                   | Look for                                  | In the model                       |
   | ------------------------------------- | ----------------------------------------- | ---------------------------------- |
   | What does it remember?                | Fields, rows of a table                   | [variables](../learn/remember.mdx) |
   | What can happen? When does it say no? | Methods, and their first few `if`s        | [actions](../learn/happen.mdx)     |
   | What would be terrible?               | Comments, old bug reports, your own fears | [rules](../learn/true.mdx)         |

3. **Write the model as the code is,** not as it should be. If the code looks first and takes later, write [two steps](../learn/many.mdx). If you make it nicer, you hide the mistake.

4. **Check the model.** If a rule fails, read the story and look into the code: can this really happen? Often it can, and you have found your bug.

5. **Write a second model that says what each method should do,** if the first one has a `process` or [messages](../learn/talk.mdx). Give each method one `action` that does everything in one go, like [the cookie jar](../connect/bind.mdx#the-model). Qedo can’t connect a `process` or messages to a method yet. And this is the better question for the code anyway: does it look as if each method happened in one go? Use this second model from here on.

6. **Tell Qedo where the code is.** Put this line at the top of the model:

   ```qedo
   @location("jar.go")
   ```

   Then see which methods it finds:

   ```sh
   qedo bindings cookie-jar.qed --resolve
   ```

   [Bind your code](../connect/bind.mdx#when-the-names-are-different) shows what to do when the names are different.

7. **Compare them.** Choose what fits your code:
   - You can set it to a given state and look at it: [generate tests](../connect/generate-tests.mdx).
   - You can’t, but you can add a line that logs each step: [check real runs](../connect/logs.mdx).
   - It is one small method: [prove it](../connect/prove.mdx). You don’t have to change the code at all.
   - Two things happen at once: [find the race](find-a-race.mdx).

8. **Read each difference.** Either the code is wrong or the model is. Both are good to know. Fix the one that is wrong, and go on until they agree.

## If you may not touch the code

You don’t have to. The line with `@location` is in your model, and a proof only reads the code. For generated tests, write [a small wrapper](../connect/bind.mdx#does-my-code-fit) if the code has no way to set and read its state.

If you may not change the model either, put the link between them in [a separate file](../generated/attached-models.md). `qedo prove` can’t use such a file for an ordinary `struct` in Go or Rust.

## Next

[Keep it checked in CI](ci.md), so they still agree next month.
