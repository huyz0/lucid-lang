---- MODULE DieHard ----
\* Mirror of crates/lucid-core/tests/scenarios/die_hard.lucid.
EXTENDS Naturals
VARIABLES small, big
vars == <<small, big>>
Min(a, b) == IF a < b THEN a ELSE b
Init == small = 0 /\ big = 0
FillSmall == small' = 3 /\ big' = big
FillBig == big' = 5 /\ small' = small
EmptySmall == small' = 0 /\ big' = big
EmptyBig == big' = 0 /\ small' = small
SmallToBig == LET pour == Min(small, 5 - big) IN small' = small - pour /\ big' = big + pour
BigToSmall == LET pour == Min(big, 3 - small) IN big' = big - pour /\ small' = small + pour
Next == FillSmall \/ FillBig \/ EmptySmall \/ EmptyBig \/ SmallToBig \/ BigToSmall
NotFour == big /= 4
====
