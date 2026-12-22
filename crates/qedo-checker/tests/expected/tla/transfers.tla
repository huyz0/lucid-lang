-------------------- MODULE transfers --------------------
\* Two transfers
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Transfer == 1..2

VARIABLES alice, bob, a, b, pc
vars == <<alice, bob, a, b, pc>>

TypeOK ==
    /\ alice \in 0..100
    /\ bob \in 0..100
    /\ a \in [Transfer -> 0..100]
    /\ b \in [Transfer -> 0..100]

Init ==
    /\ alice = 50
    /\ bob = 50
    /\ a = [self \in Transfer |-> 0]
    /\ b = [self \in Transfer |-> 0]
    /\ pc = [self \in Transfer |-> "start"]

Transfer_start(self) ==
    /\ pc[self] = "start"
    /\ a' = [a EXCEPT ![self] = alice]
    /\ pc' = [pc EXCEPT ![self] = "read_bob"]
    /\ UNCHANGED <<alice, bob, b>>

Transfer_read_bob(self) ==
    /\ pc[self] = "read_bob"
    /\ b' = [b EXCEPT ![self] = bob]
    /\ pc' = [pc EXCEPT ![self] = "write"]
    /\ UNCHANGED <<alice, bob, a>>

Transfer_write(self) ==
    /\ pc[self] = "write"
    /\ Assert((a[self] - 10) \in 0..100, "alice would leave its type")
    /\ Assert((b[self] + 10) \in 0..100, "bob would leave its type")
    /\ alice' = a[self] - 10
    /\ bob' = b[self] + 10
    /\ pc' = [pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED <<a, b>>

Transfer_process(self) ==
    \/ Transfer_start(self)
    \/ Transfer_read_bob(self)
    \/ Transfer_write(self)

Next ==
    \/ \E self \in Transfer: Transfer_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Transfer: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* money is conserved
money_is_conserved == alice + bob = 100

\* both transfers can finish
\* Possible if TLC finds this violated.
both_transfers_can_finish == ~(\A t \in Transfer: pc[t] = "Done")
=========================================================

---- transfers.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT money_is_conserved

---- transfers_both_transfers_can_finish.cfg: both transfers can finish
SPECIFICATION Spec
CONSTANT none = none
INVARIANT both_transfers_can_finish
