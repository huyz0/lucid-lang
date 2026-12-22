-------------------- MODULE ewd426 --------------------
\* EWD 426
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES c
vars == <<c>>

privileged(i) == IF i = 0 THEN c[0] = c[3 - 1] ELSE c[i] # c[i - 1]
privileged_2(i) == IF i = 0 THEN c[0] = c[3 - 1] ELSE c[i] # c[i - 1]
privileged_3(i) == IF i = 0 THEN c[0] = c[3 - 1] ELSE c[i] # c[i - 1]
tokens == Cardinality({i \in 0..(3 - 1): privileged_3(i)})

TypeOK ==
    /\ c \in [0..2 -> 0..3]

Init ==
    /\ c \in [0..2 -> 0..3]

Bottom ==
    /\ privileged(0)
    /\ c' = [c EXCEPT ![0] = (c[3 - 1] + 1) % 4]

Other ==
    /\ \E i \in {1, 2}:
         /\ privileged_2(i)
         /\ c' = [c EXCEPT ![i] = c[i - 1]]

Next ==
    \/ Bottom
    \/ Other

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Bottom /\ ~ENABLED (Bottom /\ UNCHANGED vars))
    /\ WF_vars(Other /\ ~ENABLED (Other /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* always some token
always_some_token == tokens >= 1

\* stabilizes
stabilizes == <>([](tokens = 1))

\* Left out: "can always stabilize": TLA+ cannot say that something stays possible.
======================================================

---- ewd426.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT always_some_token
PROPERTY stabilizes

---- left out: can always stabilize: TLA+ cannot say that something stays possible
