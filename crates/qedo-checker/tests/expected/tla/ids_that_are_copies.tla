-------------------- MODULE ids_that_are_copies --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Client == {"ana", "ben"}
Helper == {"ana", "ben"}

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..1

Init ==
    /\ x = 0

Do(self) ==
    /\ x' = 1 - x

Go(self) ==
    /\ self = self
    /\ x' = 1 - x

Next ==
    \/ \E self \in Client: Do(self)
    \/ \E self \in Helper: Go(self)

Spec == Init /\ [][Next]_vars

\* a helper
a_helper == \A h \in Helper: h = h

\* other way round
other_way_round == \A h \in Helper: h = h

\* a client
a_client == \A h \in Helper: \E c \in Client: h = c
===================================================================

---- ids_that_are_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a_helper
INVARIANT other_way_round
INVARIANT a_client
