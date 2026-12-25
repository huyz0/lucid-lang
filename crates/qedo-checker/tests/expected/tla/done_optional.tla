-------------------- MODULE done_optional --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
W == 1..2

VARIABLES who, n, pc, alive
vars == <<who, n, pc, alive>>

TypeOK ==
    /\ who \in W \cup {none}
    /\ n \in 0..1
    /\ alive \in [W -> BOOLEAN]

Init ==
    /\ who = none
    /\ n = 0
    /\ pc = [self \in W |-> "start"]
    /\ alive = [self \in W |-> FALSE]

Start ==
    /\ (who = none \/ ~alive[who]) = TRUE
    /\ (\E c \in W: ~alive[c]) = TRUE
    /\ LET new == Min({c \in W: ~alive[c]})
       IN  /\ alive' = [alive EXCEPT ![new] = TRUE]
           /\ UNCHANGED <<who, n, pc>>

Watch ==
    /\ n = 1
    /\ \E w \in W:
         /\ who' = w
         /\ UNCHANGED <<n, pc, alive>>

W_start(self) ==
    /\ alive[self]
    /\ pc[self] = "start"
    /\ n' = 1 - n
    /\ pc' = [pc EXCEPT ![self] = "rest"]
    /\ UNCHANGED <<who, alive>>

W_rest(self) ==
    /\ alive[self]
    /\ pc[self] = "rest"
    /\ n' = 1 - n
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ alive' = [alive EXCEPT ![self] = FALSE]
    /\ UNCHANGED who

W_process(self) ==
    \/ W_start(self)
    \/ W_rest(self)

Next ==
    \/ Start
    \/ Watch
    \/ \E self \in W: W_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in W: ~alive[c]
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* watching
\* Possible if TLC finds this violated.
watching == TypeOK => ~(who # none /\ alive[who] /\ pc[who] = "rest")
=============================================================

---- done_optional.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- done_optional_watching.cfg: watching
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT watching
