---- MODULE Missionaries ----
\* Mirror of crates/lucid-core/tests/scenarios/missionaries.lucid.
EXTENDS Naturals
VARIABLES boat, missionaries, cannibals
Banks == {"east", "west"}
OtherBank(b) == IF b = "east" THEN "west" ELSE "east"
Safe(b) == missionaries[b] = 0 \/ missionaries[b] >= cannibals[b]
Init == boat = "east" /\ missionaries = [b \in Banks |-> IF b = "east" THEN 3 ELSE 0]
        /\ cannibals = [b \in Banks |-> IF b = "east" THEN 3 ELSE 0]
Cross(m, c) ==
    LET to == OtherBank(boat) IN
    /\ 1 <= m + c /\ m + c <= 2
    /\ missionaries[boat] >= m /\ cannibals[boat] >= c
    /\ (missionaries[boat] - m = 0 \/ missionaries[boat] - m >= cannibals[boat] - c)
    /\ (missionaries[to] + m = 0 \/ missionaries[to] + m >= cannibals[to] + c)
    /\ missionaries' = [missionaries EXCEPT ![boat] = @ - m, ![to] = @ + m]
    /\ cannibals' = [cannibals EXCEPT ![boat] = @ - c, ![to] = @ + c]
    /\ boat' = to
Next == \E m, c \in 0..2 : Cross(m, c)
NobodyEaten == Safe("east") /\ Safe("west")
NotSolved == ~(missionaries["west"] = 3 /\ cannibals["west"] = 3)
====
