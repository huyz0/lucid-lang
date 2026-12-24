---
slug: /workflows/design-first
sidebar_label: Design first, then code
---

# Design first, then code

**Use this when** you are about to build something where the order of things matters: payments, bookings, locks, queues, anything that can be tried twice.

**You get** a design whose mistakes you found before writing any code, and tests that keep the code true to it.

It is cheaper to move a wall on the plan than in the house.

## The steps

1. **Say it in three lists.** On paper is fine:
   - What must be remembered? The cookies in the jar.
   - What can happen? A kid takes one. Somebody fills the jar.
   - What must always be true? No cookie goes missing.

2. **Write them as a model.** The lists become [variables](../learn/remember.mdx), [actions](../learn/happen.mdx) and [rules](../learn/true.mdx). Maybe somebody has done it already: `qedo patterns` lists models of [locks, retries, leases and more](../generated/patterns.md).

3. **Check it,** in [Studio](pathname:///studio/) or with the command:

   ```sh
   qedo check cookie-jar.qed
   ```

   Something will fail. That is the point! Read the story it tells, change the design, and check again.

4. **Make trouble.** Let two kids come at once. [Lose a message](../learn/talk.mdx). Let somebody stop halfway. Does it still hold?

5. **Make sure that something good can happen.** A jar that nobody can open breaks no rule. Add one rule that says what should be [possible](../learn/true.mdx), such as `possible cookies == 0`.

6. **Now write the code,** with the names of the model. An action `take` becomes a method `take`.

7. **[Bind it](../connect/bind.mdx) and [generate tests](../connect/generate-tests.mdx).** They tell you whether you built what you designed. This doesn’t work yet for a model with messages, a `process` or a `var` inside an actor. For those, [check the logs](../connect/logs.mdx) instead.

8. **[Keep it checked in CI](ci.md).** When the design changes, change the model first, and let the tests show you what to change in the code.

## How big should the model be?

Small. Leave out everything that doesn’t matter for the rules: the colour of the jar, the names of the kids, how a cookie tastes. If you can’t explain the model to a friend in two minutes, make it smaller, or make two.

## Next

You already have code? [Start from code you have](start-from-code.md).
