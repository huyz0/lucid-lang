-------------------- MODULE copy_missing_send --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES n, c
vars == <<n, c>>

TypeOK ==
    /\ n \in 0..2
    /\ \A c_1 \in P: Len(c[c_1]) <= 1 /\ c[c_1] \in Seq({"Ping", "Pong"})

Init ==
    /\ n = 1
    /\ c = [self \in P |-> <<>>]

A ==
    /\ n' = (n + 1) % 3
    /\ UNCHANGED c

B ==
    /\ LET to == (IF n \in P THEN n ELSE Assert(FALSE, "there is no such copy of P"))
       IN  /\ c' = [c EXCEPT ![to] = IF Len(c[to]) < 1 THEN Append(c[to], "Ping") ELSE c[to]]
           /\ UNCHANGED n

On_Ping(self) ==
    /\ c[self] # <<>>
    /\ LET msg == Head(c[self])
       IN  /\ msg = "Ping"
           /\ n' = 1
           /\ c' = [c EXCEPT ![self] = Tail(c[self])]

Next ==
    \/ A
    \/ B
    \/ \E self \in P: On_Ping(self)

Spec == Init /\ [][Next]_vars
=================================================================

---- copy_missing_send.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
