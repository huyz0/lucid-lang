-------------------- MODULE none_guarded --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES h, o, x, y
vars == <<h, o, x, y>>

TypeOK ==
    /\ h \in P \cup {none}
    /\ o \in {1} \cup {none}
    /\ x \in [P -> 0..2]
    /\ y \in 0..1

Init ==
    /\ h = none
    /\ o = none
    /\ x = [self \in P |-> 0]
    /\ y = 0

Set ==
    /\ \E p \in {none, 1}:
         /\ (p # none => Assert(p # none, "there is no copy here"))
         /\ (h # none => Assert(h # none, "there is no copy here"))
         /\ h' = (IF h # none THEN none ELSE 2)
         /\ x' = (IF h # none THEN [x EXCEPT ![p] = IF p # none THEN 1 ELSE x[p], ![h] = 2] ELSE [x EXCEPT ![p] = IF p # none THEN 1 ELSE x[p]])
         /\ UNCHANGED <<o, y>>

Single ==
    /\ (o # none => Assert(o # none, "there is no copy here"))
    /\ o' = (IF o # none THEN none ELSE 1)
    /\ y' = (IF o # none THEN 1 - (IF o # none THEN y ELSE Assert(FALSE, "there is no copy here")) ELSE y)
    /\ UNCHANGED <<h, x>>

Next ==
    \/ Set
    \/ Single

Spec == Init /\ [][Next]_vars

\* ids
ids == h = none \/ (IF h # none THEN h ELSE Assert(FALSE, "there is no copy here")) = 2

\* one
one == o = none \/ (IF o # none THEN y ELSE Assert(FALSE, "there is no copy here")) <= 1
============================================================

---- none_guarded.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT ids
INVARIANT one
