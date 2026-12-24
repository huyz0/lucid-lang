-------------------- MODULE sets_of_copies --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == 1..3

VARIABLES p, m, o, y, next, box
vars == <<p, m, o, y, next, box>>

TypeOK ==
    /\ p \in {1, 2}
    /\ m \in [1..2 -> {1, 2}]
    /\ o \in {1, 2} \cup {none}
    /\ y \in [A -> 0..1]
    /\ next \in [A -> {1, 2}]
    /\ \A c \in A: Len(box[c]) <= 1 /\ box[c] \in Seq(0..1)

Init ==
    /\ p = 1
    /\ m = (2 :> 2) @@ (1 :> 1)
    /\ o = none
    /\ y = [self \in A |-> 0]
    /\ next = [self \in A |-> 1]
    /\ box = [self \in A |-> <<>>]

Q ==
    /\ y' = [y EXCEPT ![p] = 1 - y[p]]
    /\ UNCHANGED <<p, m, o, next, box>>

R ==
    /\ p' = 2
    /\ y' = [y EXCEPT ![next[p]] = 1]
    /\ UNCHANGED <<m, o, next, box>>

M ==
    /\ next' = [next EXCEPT ![m[2]] = p]
    /\ UNCHANGED <<p, m, o, y, box>>

N ==
    /\ \E q \in {1, 2}:
         /\ o' = q
         /\ y' = [y EXCEPT ![q] = 0]
         /\ UNCHANGED <<p, m, next, box>>

O ==
    /\ o # none
    /\ Assert(o # none, "there is no copy here")
    /\ y' = [y EXCEPT ![o] = 1]
    /\ UNCHANGED <<p, m, o, next, box>>

B ==
    /\ Len(box[p]) < 1
    /\ box' = [box EXCEPT ![p] = Append(box[p], 1)]
    /\ UNCHANGED <<p, m, o, y, next>>

Next ==
    \/ Q
    \/ R
    \/ M
    \/ N
    \/ O
    \/ B

Spec == Init /\ [][Next]_vars

\* first
\* Possible if TLC finds this violated.
first == TypeOK => ~(y[p] = 1)

\* second
\* Possible if TLC finds this violated.
second == TypeOK => ~(y[2] = 1 /\ o = 2)

\* third
third == y[3] = 0
==============================================================

---- sets_of_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT third

---- sets_of_copies_first.cfg: first
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT first

---- sets_of_copies_second.cfg: second
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT second
