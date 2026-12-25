-------------------- MODULE property_errors --------------------
\* Property errors
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES x, last, matched
vars == <<x, last, matched>>

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0
    /\ last = [events |-> <<>>, ended |-> FALSE]
    /\ matched = (IF Quot(4, x - 2) = 1 THEN {1} ELSE {})

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]
    /\ matched' = (IF Quot(4, x' - 2) = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Up" /\ e.actor = none) THEN {2} ELSE {}) \cup (matched \cap {1})

Up ==
    /\ x < 2
    /\ x' = x + 1
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Up"]>>, FALSE)

Next ==
    \/ Up

\* The run may stop here, so this is no deadlock.
Ended == x = 2
Terminating == Ended /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ UNCHANGED <<x, matched>>

Fairness ==
    /\ WF_vars(Up)
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* invariant
invariant == Quot(4, x) >= 0

\* possible
\* Possible if TLC finds this violated.
possible == TypeOK => ~(Quot(4, x) = 9)

\* conserved
conserved == [][Quot(4, 2 - x') = Quot(4, 2 - x)]_vars

\* temporal
temporal == <>(Quot(4, x - 1) = 2)

\* pattern
pattern == 2 \notin matched

\* step
step == last.ended \/ ((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Up" /\ e.actor = none) => Quot(4, x - 2) > 0)

\* Left out: "always possible": TLA+ cannot say that something stays possible.
===============================================================

---- property_errors.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT invariant
INVARIANT pattern
INVARIANT step
PROPERTY conserved
PROPERTY temporal

---- property_errors_possible.cfg: possible
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT possible

---- left out: always possible: TLA+ cannot say that something stays possible
