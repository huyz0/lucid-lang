-------------------- MODULE arrows --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, l
vars == <<x, l>>

TypeOK ==
    /\ x \in 0..3
    /\ Len(l) <= 2 /\ l \in Seq(0..1)

Init ==
    /\ x = 0
    /\ l = <<>>

Count ==
    /\ ((x > 1 => (l = <<>> \/ l[1] = 0)) => x < 3)
    /\ x' = (x + 1) % 4
    /\ UNCHANGED l

Grow ==
    /\ (x = 1 => (l = <<>> \/ l[1] = 1)) = TRUE
    /\ Len(l) < 2
    /\ l' = Append(l, x % 2)
    /\ UNCHANGED x

Clear ==
    /\ (Len(l) = 2 => x = 3)
    /\ l' = <<>>
    /\ UNCHANGED x

Next ==
    \/ Count
    \/ Grow
    \/ Clear

Spec == Init /\ [][Next]_vars

\* full
\* Possible if TLC finds this violated.
full == TypeOK => ~(Len(l) = 2)

\* three
\* Possible if TLC finds this violated.
three == TypeOK => ~(x = 3)
======================================================

---- arrows.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- arrows_full.cfg: full
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT full

---- arrows_three.cfg: three
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT three
