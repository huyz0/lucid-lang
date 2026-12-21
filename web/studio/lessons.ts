import quorum from "./quorum.lucid";
import retry from "./retry.lucid";

const examples: [string, string, string, string, string][] = [
  [
    "retry",
    "Bounded retries",
    "Control flow",
    "Follow a worker through nested decisions. See how a loop exits and where another actor could run.",
    retry,
  ],
  [
    "peterson",
    "Peterson’s mutual exclusion",
    "Concurrency",
    "Two processes share one critical section. See how announcing intent and yielding priority prevent simultaneous entry.",
    `model "Peterson's algorithm"

# The two flags record interest. The turn breaks a tie.
var interested: map 1..2 to bool = map i in 1..2: false
var turn: 1..2 = 1
var inside: 0..2 = 0

# IDs are 1 and 2, so subtraction finds the other process.
def other(p: P) = 3 - p.id

actor P count 2:
    process:
        loop:
            interested[me.id] = true
            then yield_turn
            turn = other(me)
            then wait
            # Enter if uncontested or if the tie favors me.
            when not interested[other(me)] or turn == me.id
            inside += 1
            then critical
            # The other process can run while I am inside.
            inside -= 1
            interested[me.id] = false
            then outside

# Try replacing the guard with 'when true'. Replay the failure.
expect "Mutual exclusion": always inside <= 1

# Blue marks states with a process in the critical section.
view:
    inside as state colours {1: "blue"}`,
  ],
  [
    "philosophers",
    "Dining philosophers",
    "Deadlock",
    "Three neighbors need two forks each. Experiment with the order of acquisition to create a circular wait.",
    `model "Dining philosophers"

# Fork i sits between two neighbors. Only one can hold it.
const N = 3
var holder: map 1..N to Phil or none = map i in 1..N: none
def left(p: Phil) = p.id
def right(p: Phil) = p.id mod N + 1

# Reverse the order for the last philosopher. Everyone
# now takes the lower numbered fork first.
def first_fork(p: Phil) = right(p) if p.id == N else left(p)
def second_fork(p: Phil) = left(p) if p.id == N else right(p)

actor Phil count N:
    process:
        loop:
            when holder[first_fork(me)] == none
            holder[first_fork(me)] = me
            then take_second
            # Holding one fork while waiting creates the risk.
            when holder[second_fork(me)] == none
            holder[second_fork(me)] = me
            then eat
            holder[first_fork(me)] = none
            holder[second_fork(me)] = none

# Try first_fork = left(p) and second_fork = right(p)
# for everyone. Inspect the no-deadlock counterexample.
expect "Eating is reachable": possible (some p in Phil: p is at eat)`,
  ],
  [
    "buffer",
    "Producer and consumer",
    "Coordination",
    "Explore backpressure in a bounded FIFO. Guards suspend the producer on a full queue and the consumer on an empty one.",
    `model "Bounded buffer"

# A tiny buffer makes every occupancy easy to inspect.
const Capacity = 2
var buffer: list of 0..1 max Capacity = []

actor Producer:
    var item: 0..1 = 0
    process:
        loop:
            # Check and append in one atomic step.
            when len(buffer) < Capacity
            buffer = append(buffer, item)
            item = 1 - item

actor Consumer:
    var last_item: 0..1 = 0
    process:
        loop:
            # FIFO reads the oldest item and drops the head.
            when len(buffer) > 0
            last_item = first(buffer)
            buffer = rest(buffer)

# Try Capacity = 1 and compare the reachable state count.
expect "Within bounds": always len(buffer) <= Capacity
expect "Can fill up": possible len(buffer) == Capacity`,
  ],
  [
    "lost-update",
    "Lost update",
    "Find the bug",
    "Two workers increment a shared counter. Replay a failing interleaving and repair it by making the update atomic.",
    `model "Lost update"

var total: 0..2 = 0

actor Worker count 2:
    # Each copy owns its own snapshot.
    var snapshot: 0..2 = 0
    process:
        snapshot = total
        # Both workers can read zero before either writes.
        then write
        total = snapshot + 1

# This deliberately fails. Select the failure to see why.
# Try deleting 'then write' to make read and write atomic.
expect "Both increments survive": always (not (all w in Worker: w is done) or total == 2)`,
  ],
  [
    "two-phase",
    "Two-phase commit",
    "Distributed systems",
    "A coordinator collects two votes before deciding. Inspect the vote branches and the rule that a single rejection prevents commit.",
    `model "Two-phase commit"

# Distinct votes travel through a shared, bounded mailbox.
type Vote = Yes | No
type Decision = pending | committed | aborted
channel votes: Vote max 2
var outcome: Decision = pending

actor Participant count 2:
    process:
        # Explore every pair of votes, including disagreement.
        pick agrees from {true, false}
        if agrees:
            send Yes on votes
        else:
            send No on votes

actor Coordinator:
    var approvals: 0..2 = 0
    process:
        # Phase one collects both votes, one per step.
        receive a from votes
        if a == Yes:
            approvals += 1
        then second_vote
        receive b from votes
        if b == Yes:
            approvals += 1
        then decide
        # Phase two publishes one shared decision.
        if approvals == 2:
            outcome = committed
        else:
            outcome = aborted

# Try changing the threshold to 1 to violate unanimity.
# This small model omits crashes and decision delivery.
expect "Unanimous commit": always (outcome != committed or Coordinator.approvals == 2)
expect "Commit is possible": possible outcome == committed
expect "Abort is possible": possible outcome == aborted

# Map the decision values once for the graph and inspector.
view:
    Decision as colours {pending: "amber", committed: "green", aborted: "red"}`,
  ],
  [
    "quorum",
    "Majority vote",
    "Expressions",
    "Three voters decide whether a proposal passes. Edit nested conditions and a multiline call, then check how the verdict changes.",
    quorum,
  ],
];
export const lessons = examples.map(
  ([name, title, topic, description, source]) => ({
    name,
    title,
    topic,
    description,
    source: source.trim().replaceAll("\r", ""),
  }),
);
