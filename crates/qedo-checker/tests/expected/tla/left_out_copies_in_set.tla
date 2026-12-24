-------------------- MODULE left_out_copies_in_set --------------------
\* Copies and elements in sets
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == {"red", "blue"}

VARIABLES x, y, z, n
vars == <<x, y, z, n>>

TypeOK ==
    /\ x \in {<<"red", 1>>, <<"blue", 1>>}
    /\ y \in {<<"red", 1>>, <<"blue", 1>>}
    /\ z \in {"red", "blue"}
    /\ n \in [A -> 0..1]

Init ==
    /\ x = <<"red", 1>>
    /\ y = <<"red", 1>>
    /\ z = "red"
    /\ n = [self \in A |-> 0]

Count ==
    /\ Assert(1 \in DOMAIN x, "x has no such place")
    /\ n' = [n EXCEPT ![x[1]] = 1]
    /\ UNCHANGED <<x, y, z>>

Copy ==
    /\ Assert(1 \in DOMAIN x, "x has no such place")
    /\ x' = [x EXCEPT ![1] = "blue"]
    /\ UNCHANGED <<y, z, n>>

Element ==
    /\ Assert(1 \in DOMAIN y, "y has no such place")
    /\ y' = [y EXCEPT ![1] = "blue"]
    /\ UNCHANGED <<x, z, n>>

Whole ==
    /\ y' = <<"red", 1>>
    /\ UNCHANGED <<x, z, n>>

One ==
    /\ z' = "blue"
    /\ UNCHANGED <<x, y, n>>

Next ==
    \/ Count
    \/ Copy
    \/ Element
    \/ Whole
    \/ One

Spec == Init /\ [][Next]_vars

\* both count
\* Possible if TLC finds this violated.
both_count == TypeOK => ~(n["red"] = 1 /\ n["blue"] = 1)

\* Left out: "in the sets": this mixes copies of an actor with other values that are written the same in TLA+.
======================================================================

---- left_out_copies_in_set.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- left_out_copies_in_set_both_count.cfg: both count
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT both_count

---- left out: in the sets: this mixes copies of an actor with other values that are written the same in TLA+
