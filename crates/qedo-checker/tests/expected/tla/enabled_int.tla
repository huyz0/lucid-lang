-------------------- MODULE enabled_int --------------------
\* Enabled past the bound
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, p, small, sent, pc, points, wire
vars == <<x, p, small, sent, pc, points, wire>>

TypeOK ==
    /\ x \in Int
    /\ p \in [x: Int]
    /\ small \in 0..1
    /\ sent \in BOOLEAN
    /\ Len(points) <= 1 /\ points \in Seq([x: Int])
    /\ Len(wire) <= 1 /\ wire \in Seq(Int)

Init ==
    /\ x = 0
    /\ p = [x |-> 0]
    /\ small = 0
    /\ sent = FALSE
    /\ pc = "start"
    /\ points = <<>>
    /\ wire = <<>>

Up ==
    /\ IF (x + 1) \in -1..2
       THEN /\ x' = x + 1
            /\ UNCHANGED <<p, small, sent, pc, points, wire>>
       ELSE UNCHANGED vars

Move ==
    /\ IF [x |-> x + 1] \in [x: -1..2]
       THEN /\ p' = [x |-> x + 1]
            /\ UNCHANGED <<x, small, sent, pc, points, wire>>
       ELSE UNCHANGED vars

Small ==
    /\ small' = small + x
    /\ UNCHANGED <<x, p, sent, pc, points, wire>>

point ==
    /\ IF [x |-> x + 1] \in [x: -1..2]
       THEN /\ Len(points) < 1
            /\ points' = Append(points, [x |-> x + 1])
            /\ UNCHANGED <<x, p, small, sent, pc, wire>>
       ELSE UNCHANGED vars

On__ ==
    /\ points # <<>>
    /\ LET msg == Head(points)
       IN  /\ small' = small
           /\ points' = Tail(points)
           /\ UNCHANGED <<x, p, sent, pc, wire>>

Sender_start ==
    /\ pc = "start"
    /\ ~sent
    /\ IF (x + 1) \in -1..2
       THEN /\ Len(wire) < 1
            /\ sent' = TRUE
            /\ pc' = "more"
            /\ wire' = Append(wire, x + 1)
            /\ UNCHANGED <<x, p, small, points>>
       ELSE UNCHANGED vars

Sender_more ==
    /\ pc = "more"
    /\ IF (x + 1) \in -1..2
       THEN /\ x' = x + 1
            /\ pc' = "start"
            /\ UNCHANGED <<p, small, sent, points, wire>>
       ELSE UNCHANGED vars

Sender_process ==
    \/ Sender_start
    \/ Sender_more

Reader_On__ ==
    /\ wire # <<>>
    /\ LET msg == Head(wire)
       IN  /\ sent' = FALSE
           /\ wire' = Tail(wire)
           /\ UNCHANGED <<x, p, small, pc, points>>

Next ==
    \/ Up
    \/ Move
    \/ Small
    \/ point
    \/ On__
    \/ Sender_process
    \/ Reader_On__

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* Left out: "up": `enabled` is not supported yet.

\* Left out: "a field": `enabled` is not supported yet.

\* Left out: "a message": `enabled` is not supported yet.

\* Left out: "a message with a field": `enabled` is not supported yet.

\* Left out: "a process": `enabled` is not supported yet.

\* Left out: "an error is not a step": `enabled` is not supported yet.
===========================================================

---- enabled_int.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- left out: up: `enabled` is not supported yet

---- left out: a field: `enabled` is not supported yet

---- left out: a message: `enabled` is not supported yet

---- left out: a message with a field: `enabled` is not supported yet

---- left out: a process: `enabled` is not supported yet

---- left out: an error is not a step: `enabled` is not supported yet
