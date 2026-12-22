# Patterns

Lucid has models of common designs built in. A design that
[refines](refinement.md) one follows its rules. Say what its names mean in your
model:

```lucid
refines "patterns/lock" where:
    Owners means Worker
    held means map w in Worker: w is at critical
```

`lucid check` then looks for a step that the pattern does not allow, and
`lucid induct` proves that there is none for any number of workers.

| Pattern | What it promises | Names to give a meaning | Example |
|---|---|---|---|
| `patterns/lock` | One owner at a time | `Owners`, `held` | [spin lock](../examples/patterns/spin_lock.lucid) |
| `patterns/read_write_lock` | Many readers or one writer | `Owners`, `reading`, `writing` | [shared file](../examples/patterns/shared_file.lucid) |
| `patterns/semaphore` | At most `Places` owners | `Owners`, `Places`, `held` | [connection pool](../examples/patterns/connection_pool.lucid) |
| `patterns/lease` | A late owner's token is refused | `granted`, `accepted` | [leader writes](../examples/patterns/leader_writes.lucid) |
| `patterns/once` | A repeated request takes effect once | `Requests`, `effects` | [payments](../examples/patterns/payments.lucid) |
| `patterns/retry` | A limited number of tries, none after success | `Requests`, `Most`, `tries`, `succeeded` | [webhook](../examples/patterns/webhook.lucid) |
| `patterns/saga` | Every step done, or those done undone in reverse order | `Sagas`, `Last`, `made`, `undoing` | [order](../examples/patterns/order.lucid) |
| `patterns/permission` | A right is used only while a user has it | `Users`, `Rights`, `allowed`, `used` | [documents](../examples/patterns/documents.lucid) |

A name that your model also uses for the same thing needs no meaning.
`lucid patterns` lists the patterns, and `lucid patterns lock` prints one. To
change a pattern, save it to a file and refine that file.

## Mistakes that they find

The tests change one line of each example and check that the pattern finds it:

- a worker tests a flag in one step and sets it in the next
- a client reads while another writes
- a pool counts a connection as free while a query still uses it
- the store does not compare tokens, so a paused leader overwrites newer data
- the server does not remember a payment, so a repeated request charges again
- a timeout sends a webhook again after it was delivered
- an order is cancelled after the card was charged, without a refund
- a user keeps a document open after losing the right to it

## What a pattern does not promise

A pattern limits what a design does, not that it does anything. No pattern says
that a lock is free again some day or that a retry succeeds. Write such rules in
your model, for example `always (p is at waiting implies eventually p is at
critical)`.

A pattern is about the model. To connect the model to code, see
[`flow-format.md`](flow-format.md) for proofs and the
[README](../README.md) for checks of logged runs.
