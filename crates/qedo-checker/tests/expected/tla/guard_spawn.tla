-------------------- MODULE guard_spawn --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
W == 1..2

VARIABLES r, t, k, pc, alive
vars == <<r, t, k, pc, alive>>

TypeOK ==
    /\ r = none \/ (Len(r) <= 2 /\ r \in Seq(0..7))
    /\ t \in 0..1
    /\ k \in [W -> 0..1]
    /\ alive \in [W -> BOOLEAN]

Init ==
    /\ r = none
    /\ t = 0
    /\ k = [self \in W |-> 0]
    /\ pc = [self \in W |-> "start"]
    /\ alive = [self \in W |-> FALSE]

A ==
    /\ (Assert((IF t = 0 THEN none ELSE <<(t + 7) - t>>) = none \/ (Len((IF t = 0 THEN none ELSE <<(t + 7) - t>>)) <= 2 /\ (IF t = 0 THEN none ELSE <<(t + 7) - t>>) \in Seq(0..7)), "r would leave its type")) = TRUE
    /\ (\E c \in W: ~alive[c]) = TRUE
    /\ LET new == Min({c \in W: ~alive[c]})
       IN  /\ r' = (IF t = 0 THEN none ELSE <<(t + 7) - t>>)
           /\ k' = [k EXCEPT ![new] = 1 - t]
           /\ alive' = [alive EXCEPT ![new] = TRUE]
           /\ UNCHANGED <<t, pc>>

W_start(self) ==
    /\ alive[self]
    /\ pc[self] = "start"
    /\ t' = k[self]
    /\ k' = [k EXCEPT ![self] = 0]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ alive' = [alive EXCEPT ![self] = FALSE]
    /\ UNCHANGED r

W_process(self) ==
    \/ W_start(self)

Next ==
    \/ A
    \/ \E self \in W: W_process(self)

Spec == Init /\ [][Next]_vars
===========================================================

---- guard_spawn.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
