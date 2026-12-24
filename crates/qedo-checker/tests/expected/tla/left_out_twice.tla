-------------------- MODULE left_out_twice --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

VARIABLES n, s
vars == <<n, s>>

TypeOK ==
    /\ n \in 0..2
    /\ s \in SUBSET (SUBSET (0..1))

Init ==
    /\ n = 0
    /\ s = {{0}, {1}}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    TRUE

A ==
    /\ n' = (n + 1) % 3
    /\ UNCHANGED s
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A"]>>, FALSE)

B ==
    /\ s' = {{0, 1}}
    /\ UNCHANGED n
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "B"]>>, FALSE)

Next ==
    \/ A
    \/ B

Spec == Init /\ [][Next]_vars

\* other
other == n < 3

\* Left out: "pattern": this depends on the order of values that are not numbers or names.

\* Left out: "rule": this depends on the order of values that are not numbers or names.
==============================================================

---- left_out_twice.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT other

---- left out: pattern: this depends on the order of values that are not numbers or names

---- left out: rule: this depends on the order of values that are not numbers or names
