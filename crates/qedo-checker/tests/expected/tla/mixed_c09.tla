-------------------- MODULE mixed_c09 --------------------
\* e
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

C == {"ana", "ben"}
P == 1..2

VARIABLES ph, on_, ids, li, mm, win, pp, who, cc, z, x, q
vars == <<ph, on_, ids, li, mm, win, pp, who, cc, z, x, q>>

TypeOK ==
    /\ ph \in {"low", "mid", "high"}
    /\ on_ \in (0..3) \cup {none}
    /\ ids \in SUBSET (1..2)
    /\ Len(li) <= 2 /\ li \in Seq(1..2)
    /\ mm \in [1..2 -> 0..2]
    /\ win \in 0..2
    /\ pp \in P \cup {none}
    /\ who \in {"ana", "ben"}
    /\ cc \in C \cup {none}
    /\ z \in [C -> 0..1]
    /\ x \in [P -> 0..2]
    /\ Len(q) <= 1 /\ q \in Seq([type: {"Data"}, id: 1..2, n: 0..2] \cup [type: {"Ping"}])

Init ==
    /\ ph = "mid"
    /\ on_ = none
    /\ ids = {}
    /\ li = <<>>
    /\ mm = (2 :> 0) @@ (1 :> 0)
    /\ win = 0
    /\ pp = none
    /\ who = "ana"
    /\ cc = none
    /\ z = [self \in C |-> 0]
    /\ x = [self \in P |-> 0]
    /\ q = <<>>

A(self) ==
    /\ win' = x[self]
    /\ UNCHANGED <<ph, on_, ids, li, mm, pp, who, cc, z, x, q>>

Next ==
    \/ \E self \in P: A(self)

Spec == Init /\ [][Next]_vars
=========================================================

---- mixed_c09.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
