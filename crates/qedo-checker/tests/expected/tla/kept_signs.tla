-------------------- MODULE kept_signs --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Abs(n) == IF n < 0 THEN -n ELSE n
\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q

VARIABLES v, pc, loop, x
vars == <<v, pc, loop, x>>

TypeOK ==
    /\ v \in -9..9

Init ==
    /\ v = 0
    /\ pc = "start"
    /\ loop = none
    /\ x = none

P_start ==
    /\ pc = "start"
    /\ v' = 0
    /\ pc' = "mid"
    /\ loop' = <<-2>>
    /\ x' = 3

P_mid ==
    /\ pc = "mid"
    /\ v' = Quot(-7, x)
    /\ pc' = "mid2"
    /\ loop' = loop
    /\ x' = x

P_mid2 ==
    /\ pc = "mid2"
    /\ IF loop = <<>>
       THEN /\ v' = 7 % Abs(x)
            /\ pc' = "Done"
            /\ loop' = none
            /\ x' = none
       ELSE /\ v' = 0
            /\ pc' = "mid"
            /\ loop' = Tail(loop)
            /\ x' = Head(loop)

P_process ==
    \/ P_start
    \/ P_mid
    \/ P_mid2

Next ==
    \/ P_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* a
a == ~(v = 3)

\* b
b == ~(v = 4)
==========================================================

---- kept_signs.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
INVARIANT b
