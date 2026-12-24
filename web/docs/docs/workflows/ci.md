---
slug: /workflows/ci
sidebar_label: Keep it checked in CI
---

# Keep it checked in CI

**Use this when** you have a model, and maybe tests made from it.

**You get** a build that turns red when a rule breaks, when the code stops following the model, or when somebody changes the model and forgets the tests.

CI is a computer that checks every change before it gets in. It never gets tired, and it never says “it’s only a small change”.

## The steps

1. **Install one fixed version** of `qedo`, so that the build changes only when you want it to. There are no releases yet, so name a commit of the [repository](https://github.com/huyz0/qedo/commits/main):

   ```sh
   cargo install --locked --git https://github.com/huyz0/qedo --rev COMMIT qedo-checker
   ```

2. **Check the models.** Several files in one go are fine:

   ```sh
   qedo check models/*.qed
   ```

3. **Test the code.** Commit the two files that Qedo makes, the tests and the adapter. Use [the command from “Generate tests”](../connect/generate-tests.mdx#all-in-one-command) and add `--check` before `--`:

   ```sh
   qedo tests --negative cookie-jar.qed -o tests.json \
     --bind binding_test.go --check -- go test ./...
   ```

   This is the one for Go. That page has the other languages too.

   With `--check`, Qedo writes nothing. It fails if one of the two files is old, and otherwise runs the tests.

4. **Read the logs,** if your program [keeps a diary](../connect/logs.mdx). Run it in the build, and then:

   ```sh
   qedo verify --complete cookie-jar.qed party.log
   ```

5. **Prove** the methods and models that you [proved before](../connect/prove.mdx). This needs Z3 on the build server:

   ```sh
   qedo induct any-jar.qed
   qedo prove cookie-jar.qed --lower --action Kid.take
   ```

You need only the steps for the things you use. A test that [looks for races](find-a-race.mdx) runs together with your other tests.

## An example for GitHub Actions

This checks a Go project with a model in its main folder:

```yaml title=".github/workflows/qedo.yml"
name: Qedo
on: [push, pull_request]
jobs:
  qedo:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-go@v5
        with:
          go-version: stable
      - uses: actions/cache@v4
        id: qedo
        with:
          path: ~/.cargo/bin/qedo
          key: qedo-COMMIT
      - if: steps.qedo.outputs.cache-hit != 'true'
        run: cargo install --locked --git https://github.com/huyz0/qedo --rev COMMIT qedo-checker
      - run: qedo check cookie-jar.qed
      - run: |
          qedo tests --negative cookie-jar.qed -o tests.json \
            --bind binding_test.go --check -- go test ./...
```

Write the same commit in both places. The cache keeps the command, so after the first green build it doesn’t have to be made again.

## What the answers mean

A build looks only at the exit code. These are the ones of `qedo check`:

| Code | Meaning                                                           |
| ---- | ----------------------------------------------------------------- |
| 0    | Every rule holds.                                                 |
| 1    | A rule fails, or the model gets stuck or can’t start.             |
| 2    | There is a mistake in the model or in the command.                |
| 3    | Not decided: it ran out of time or states before it could answer. |

Everything except 0 stops the build, and that is what you want. If a big model takes too long, give it fewer kids in CI, and check the bigger one at night.

## When it turns red

- **A rule fails:** the output tells the story. Read it before you change anything.
- **A file is old:** run the command without `--check`, look at the difference, and commit it.
- **A test fails:** the code and the model disagree. Decide which one is right.

Don’t delete a rule to get a green build. If the rule was wrong, say why in the commit.
