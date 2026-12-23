-------------------- MODULE fields_alike --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES t, m
vars == <<t, m>>

TypeOK ==
    /\ t \in [IN___: 0..1, IN_: 0..1, IN__: 0..1]
    /\ m \in [type: {"One"}, xWF_a_: 0..1, xWF_a: 0..1] \cup [type: {"Two"}, xWF_a: 0..1]

Init ==
    /\ t = [IN___ |-> 0, IN_ |-> 1, IN__ |-> 1]
    /\ m = [type |-> "One", xWF_a_ |-> 0, xWF_a |-> 1]

A ==
    /\ t' = [t EXCEPT !.IN___ = 1 - t.IN___]
    /\ UNCHANGED m

B ==
    /\ m' = [type |-> "Two", xWF_a |-> t.IN___]
    /\ UNCHANGED t

C ==
    /\ m' = (IF m.type = "One" THEN [type |-> "One", xWF_a_ |-> m.xWF_a, xWF_a |-> m.xWF_a_] ELSE IF m.type = "Two" THEN [type |-> "One", xWF_a_ |-> m.xWF_a, xWF_a |-> 0] ELSE m)
    /\ UNCHANGED t

Next ==
    \/ A
    \/ B
    \/ C

Spec == Init /\ [][Next]_vars

\* second
second == t.IN_ = 1

\* third
third == t.IN__ = 1

\* first
\* Possible if TLC finds this violated.
first == TypeOK => ~(t.IN___ = 1)

\* both
\* Possible if TLC finds this violated.
both == TypeOK => ~(m = [type |-> "Two", xWF_a |-> 1])
============================================================

---- fields_alike.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT second
INVARIANT third

---- fields_alike_first.cfg: first
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT first

---- fields_alike_both.cfg: both
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT both
