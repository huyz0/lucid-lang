-------------------- MODULE die_hard --------------------
\* Die Hard
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE

VARIABLES small, big
vars == <<small, big>>

TypeOK ==
    /\ small \in 0..3
    /\ big \in 0..5

Init ==
    /\ small = 0
    /\ big = 0

FillSmall ==
    /\ small' = 3
    /\ UNCHANGED big

FillBig ==
    /\ big' = 5
    /\ UNCHANGED small

EmptySmall ==
    /\ small' = 0
    /\ UNCHANGED big

EmptyBig ==
    /\ big' = 0
    /\ UNCHANGED small

SmallToBig ==
    /\ LET pour == Min({small, 5 - big})
       IN  /\ small' = small - pour
           /\ big' = big + pour

BigToSmall ==
    /\ LET pour == Min({big, 3 - small})
       IN  /\ small' = small + pour
           /\ big' = big - pour

Next ==
    \/ FillSmall
    \/ FillBig
    \/ EmptySmall
    \/ EmptyBig
    \/ SmallToBig
    \/ BigToSmall

Spec == Init /\ [][Next]_vars

\* big jug never holds 4
big_jug_never_holds_4 == big # 4

\* 4 gallons is reachable
\* Possible if TLC finds this violated.
_4_gallons_is_reachable == TypeOK => ~(big = 4)
========================================================

---- die_hard.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT big_jug_never_holds_4

---- die_hard__4_gallons_is_reachable.cfg: 4 gallons is reachable
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT _4_gallons_is_reachable
