-------------------- MODULE drop_no_copy --------------------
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
    /\ \A c \in Node: Len(q[c]) <= 1 /\ q[c] \in Seq(0..1)

Init ==
    /\ got = 0
    /\ next = 1
    /\ q = [self \in Node |-> <<>>]

Send ==
    /\ next < 3
    /\ LET to == (IF next + 1 \in Node THEN next + 1 ELSE Assert(FALSE, "there is no such copy of Node"))
       IN  /\ Assert((next + 1) \in 1..3, "next would leave its type")
           /\ next' = next + 1
           /\ q' = [q EXCEPT ![to] = IF Len(q[to]) < 1 THEN Append(q[to], 1) ELSE q[to]]
           /\ UNCHANGED got

On_message(self) ==
    /\ q[self] # <<>>
    /\ LET msg == Head(q[self])
       IN  /\ msg = 1
           /\ got' = 1
           /\ q' = [q EXCEPT ![self] = Tail(q[self])]
           /\ UNCHANGED next

Next ==
    \/ Send
    \/ \E self \in Node: On_message(self)

Spec == Init /\ [][Next]_vars

\* x
x == got < 2
============================================================

---- drop_no_copy.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x
