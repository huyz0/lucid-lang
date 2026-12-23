-------------------- MODULE init --------------------
\* Initial states
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

VARIABLES c, n, k, was_n, was_k
vars == <<c, n, k, was_n, was_k>>

TypeOK ==
    /\ c \in {"red", "green", "blue"}
    /\ n \in 0..3
    /\ k \in 0..2

Init ==
    /\ c \in {"red", "green", "blue"}
    /\ n \in {1, 2}
    /\ k \in 0..2
    /\ was_n = n
    /\ was_k = k
    /\ c # "blue"
    /\ n + k <= 3

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_n' = n
    /\ was_k' = k

Step ==
    /\ n < 3
    /\ n' = n + 1
    /\ UNCHANGED <<c, k>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Step"]>>, FALSE)

Next ==
    \/ Step

Spec == Init /\ [][Next]_vars

\* three colours minus one
three_colours_minus_one == c # "blue"

\* n grows
n_grows == n >= was_n

\* never jumps
never_jumps == n <= was_n + 1

\* k unchanged
k_unchanged == k = was_k
====================================================

---- init.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT three_colours_minus_one
INVARIANT n_grows
INVARIANT never_jumps
INVARIANT k_unchanged
