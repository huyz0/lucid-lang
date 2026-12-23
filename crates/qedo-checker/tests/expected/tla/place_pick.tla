-------------------- MODULE place_pick --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q

VARIABLES l, m, n
vars == <<l, m, n>>

TypeOK ==
    /\ Len(l) <= 1 /\ l \in Seq(0..1)
    /\ m \in [0..1 -> 0..1]
    /\ n \in 0..2

Init ==
    /\ l = <<>>
    /\ m = (1 :> 0) @@ (0 :> 0)
    /\ n = 0

A ==
    /\ IF Len(l) > 0
       THEN /\ \E z \in 0..1:
                 /\ m' = [m EXCEPT ![l[1]] = z]
                 /\ UNCHANGED <<l, n>>
       ELSE /\ l' = <<1>>
            /\ UNCHANGED <<m, n>>

B ==
    /\ (n # 0 => Assert(2 - n \in DOMAIN m, "m has no such place"))
    /\ m' = (IF n # 0 THEN [m EXCEPT ![2 - n] = 1 - m[2 - n]] ELSE m)
    /\ n' = (IF n # 0 THEN 0 ELSE 2)
    /\ UNCHANGED l

C ==
    /\ (n > 0 => Assert(Quot(2, n) - 1 \in DOMAIN m, "m has no such place"))
    /\ m' = (IF n > 0 THEN [m EXCEPT ![Quot(2, n) - 1] = 0] ELSE m)
    /\ n' = n
    /\ UNCHANGED l

Next ==
    \/ A
    \/ B
    \/ C

Spec == Init /\ [][Next]_vars
==========================================================

---- place_pick.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
