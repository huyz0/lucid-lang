-------------------- MODULE left_out_keys --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == {"ana", "ben"}

VARIABLES s, p, c
vars == <<s, p, c>>

TypeOK ==
    /\ s \in SUBSET A
    /\ p \in (A \cup {none}) \X (0..1)
    /\ c \in 0..9

Init ==
    /\ s = {}
    /\ p = <<none, 0>>
    /\ c = 0

G(self) ==
    /\ s' = {self}
    /\ p' = <<self, 1>>
    /\ UNCHANGED c

Next ==
    \/ \E self \in A: G(self)

Spec == Init /\ [][Next]_vars

\* c
c_2 == \A a \in s: a = a

\* e
\* Possible if TLC finds this violated.
e == TypeOK => ~(\E a \in A: a \in {"ana"})

\* Left out: "a": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "b": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "d": this mixes copies of an actor with other values that are written the same in TLA+.
=============================================================

---- left_out_keys.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT c_2

---- left_out_keys_e.cfg: e
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT e

---- left out: a: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: b: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: d: this mixes copies of an actor with other values that are written the same in TLA+
