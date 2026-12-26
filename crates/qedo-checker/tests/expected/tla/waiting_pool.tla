-------------------- MODULE waiting_pool --------------------
\* Pool
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
H == {1}

VARIABLES n, H_pc, alive, left, K_pc, T_pc, whose, U_pc, box
vars == <<n, H_pc, alive, left, K_pc, T_pc, whose, U_pc, box>>

TypeOK ==
    /\ n \in 0..3
    /\ alive \in [H -> BOOLEAN]
    /\ left \in 0..2
    /\ whose \in {1}
    /\ Len(box) <= 1 /\ box \in Seq(0..3)

Init ==
    /\ n = 0
    /\ H_pc = [self \in H |-> "start"]
    /\ alive = [self \in H |-> FALSE]
    /\ left = 0
    /\ K_pc = "start"
    /\ T_pc = "start"
    /\ whose = 1
    /\ U_pc = "start"
    /\ box = <<>>

Go ==
    /\ n < 2
    /\ Assert((n + 1) \in 0..3, "n would leave its type")
    /\ (\E c \in H: ~alive[c]) = TRUE
    /\ LET new == Min({c \in H: ~alive[c]})
       IN  /\ n' = n + 1
           /\ alive' = [alive EXCEPT ![new] = TRUE]
           /\ UNCHANGED <<H_pc, left, K_pc, T_pc, whose, U_pc, box>>

NotAtStart ==
    /\ ~(alive[1] /\ H_pc[1] = "start")
    /\ UNCHANGED <<n, H_pc, alive, left, K_pc, T_pc, whose, U_pc, box>>

H_start(self) ==
    /\ alive[self]
    /\ H_pc[self] = "start"
    /\ n = 3
    /\ H_pc' = [H_pc EXCEPT ![self] = "start"]
    /\ alive' = [alive EXCEPT ![self] = FALSE]
    /\ UNCHANGED <<n, left, K_pc, T_pc, whose, U_pc, box>>

H_process(self) ==
    \/ H_start(self)

K_start ==
    /\ K_pc = "start"
    /\ Len(box) < 1
    /\ K_pc' = "again"
    /\ box' = Append(box, 1)
    /\ UNCHANGED <<n, H_pc, alive, left, T_pc, whose, U_pc>>

K_again ==
    /\ K_pc = "again"
    /\ Len(box) < 1
    /\ K_pc' = "Done"
    /\ box' = Append(box, 2)
    /\ UNCHANGED <<n, H_pc, alive, left, T_pc, whose, U_pc>>

K_process ==
    \/ K_start
    \/ K_again

T_start ==
    /\ T_pc = "start"
    /\ n = 1
    /\ T_pc' = "get"
    /\ UNCHANGED <<n, H_pc, alive, left, K_pc, whose, U_pc, box>>

T_get ==
    /\ T_pc = "get"
    /\ box # <<>>
    /\ LET msg == Head(box)
       IN  /\ msg = 3
           /\ T_pc' = "Done"
           /\ box' = Tail(box)
           /\ UNCHANGED <<n, H_pc, alive, left, K_pc, whose, U_pc>>

T_process ==
    \/ T_start
    \/ T_get

U_start ==
    /\ U_pc = "start"
    /\ ~alive[whose] /\ n = 3
    /\ U_pc' = "Done"
    /\ UNCHANGED <<n, H_pc, alive, left, K_pc, T_pc, whose, box>>

U_process ==
    \/ U_start

Next ==
    \/ Go
    \/ NotAtStart
    \/ \E self \in H: H_process(self)
    \/ K_process
    \/ T_process
    \/ U_process

\* The run may stop here, so this is no deadlock.
Ended == (\A c \in H: ~alive[c]) /\ K_pc = "Done" /\ T_pc = "Done" /\ U_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
============================================================

---- waiting_pool.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
