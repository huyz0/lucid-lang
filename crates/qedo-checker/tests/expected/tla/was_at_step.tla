-------------------- MODULE was_at_step --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES x, pc, last, was_pc
vars == <<x, pc, last, was_pc>>

TypeOK ==
    /\ x \in 0..1

Init ==
    /\ x = 0
    /\ pc = "start"
    /\ last = [events |-> <<>>]
    /\ was_pc = pc

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ was_pc' = pc

P_start ==
    /\ pc = "start"
    /\ x' = 1
    /\ pc' = "busy"
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> 1, name |-> "start"]>>, FALSE)

P_busy ==
    /\ pc = "busy"
    /\ x' = 0
    /\ pc' = "rest"
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> 1, name |-> "busy"]>>, FALSE)

P_rest ==
    /\ pc = "rest"
    /\ FALSE
    /\ pc' = "Done"
    /\ UNCHANGED x
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> 1, name |-> "rest"]>>, FALSE)

P_process ==
    \/ P_start
    \/ P_busy
    \/ P_rest

Next ==
    \/ P_process

Spec == Init /\ [][Next]_vars

\* drops
drops == was_pc = "busy" => (x = 0 \/ pc = "busy")

\* rises
rises == pc = "busy" => (~(was_pc = "busy") \/ (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "busy" /\ e.actor = "P" /\ e.id = 1))

\* never
never == ~(was_pc = "busy")
===========================================================

---- was_at_step.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT drops
INVARIANT rises
INVARIANT never
