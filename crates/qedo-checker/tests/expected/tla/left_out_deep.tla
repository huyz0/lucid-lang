-------------------- MODULE left_out_deep --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

VARIABLES x, was_x
vars == <<x, was_x>>

TypeOK ==
    /\ x \in 0..3

Init ==
    /\ x = 0
    /\ was_x = x

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_x' = x

A ==
    /\ x' = (x + 1) % 4
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A"]>>, FALSE)

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* x
x_2 == x <= 3

\* Left out: "deep": `down` is needed in another state than the current one, and calls too many others or itself.
=============================================================

---- left_out_deep.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT x_2

---- left out: deep: `down` is needed in another state than the current one, and calls too many others or itself
