-------------------- MODULE any_values --------------------
\* Any values
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

W == 1..2

VARIABLES b, s, l, t, r, m, o, u, a, z
vars == <<b, s, l, t, r, m, o, u, a, z>>

TypeOK ==
    /\ b \in BOOLEAN
    /\ s \in SUBSET (0..1)
    /\ Len(l) <= 1 /\ l \in Seq(BOOLEAN)
    /\ t \in BOOLEAN \X (0..1)
    /\ r \in [x: 0..1]
    /\ m \in [0..1 -> BOOLEAN]
    /\ o \in (0..1) \cup {none}
    /\ u \in [type: {"Dot"}, n: 0..1] \cup [type: {"Empty"}]
    /\ a \in W
    /\ z \in [W -> BOOLEAN]

Init ==
    /\ b \in BOOLEAN
    /\ s \in SUBSET (0..1)
    /\ l \in {<<>>, <<FALSE>>, <<TRUE>>}
    /\ t \in BOOLEAN \X (0..1)
    /\ r \in [x: 0..1]
    /\ m \in [0..1 -> BOOLEAN]
    /\ o \in (0..1) \cup {none}
    /\ u \in [type: {"Dot"}, n: 0..1] \cup [type: {"Empty"}]
    /\ a \in W
    /\ z = [self \in W |-> FALSE]

Next ==
    FALSE

Spec == Init /\ [][Next]_vars

\* every shape
\* Possible if TLC finds this violated.
every_shape == TypeOK => ~(u = [type |-> "Dot", n |-> 1] /\ o = none /\ a = 2 /\ l = <<TRUE>> /\ s = {0, 1})

\* maps are total
maps_are_total == Cardinality(DOMAIN m) = 2
==========================================================

---- any_values.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT maps_are_total

---- any_values_every_shape.cfg: every shape
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT every_shape
