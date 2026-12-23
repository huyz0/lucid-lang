-------------------- MODULE drop_no_copy_bag --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Node == 1..2

VARIABLES got, next, q
vars == <<got, next, q>>

TypeOK ==
    /\ got \in 0..1
    /\ next \in 1..3
    /\ \A c \in Node: BagCardinality(q[c]) <= 1 /\ \A m \in DOMAIN q[c]: m \in 0..1

Init ==
    /\ got = 0
    /\ next = 1
    /\ q = [self \in Node |-> EmptyBag]

Send ==
    /\ next < 3
    /\ LET to == (IF next + 1 \in Node THEN next + 1 ELSE Assert(FALSE, "there is no such copy of Node"))
       IN  /\ Assert((next + 1) \in 1..3, "next would leave its type")
           /\ next' = next + 1
           /\ q' = [q EXCEPT ![to] = IF BagCardinality(q[to]) < 1 THEN q[to] (+) SetToBag({1}) ELSE q[to]]
           /\ UNCHANGED got

On_message(self) ==
    /\ \E msg \in BagToSet(q[self]):
         /\ msg = 1
         /\ got' = 1
         /\ q' = [q EXCEPT ![self] = q[self] (-) SetToBag({msg})]
         /\ UNCHANGED next

Next ==
    \/ Send
    \/ \E self \in Node: On_message(self)

Spec == Init /\ [][Next]_vars

\* x
x == got < 2
================================================================

---- drop_no_copy_bag.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x
