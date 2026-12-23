-------------------- MODULE drop_no_copy_key --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Node == {"ann", "bob"}

VARIABLES got, next, q
vars == <<got, next, q>>

TypeOK ==
    /\ got \in 0..1
    /\ next \in {"ann", "bob", "cat"}
    /\ \A c \in Node: Len(q[c]) <= 1 /\ q[c] \in Seq(0..1)

Init ==
    /\ got = 0
    /\ next = "bob"
    /\ q = [self \in Node |-> <<>>]

Send ==
    /\ next # "cat"
    /\ LET to == (IF "cat" \in Node THEN "cat" ELSE Assert(FALSE, "there is no such copy of Node"))
       IN  /\ next' = "cat"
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
================================================================

---- drop_no_copy_key.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x
