-------------------- MODULE missionaries --------------------
\* Missionaries and cannibals
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES boat, missionaries, cannibals
vars == <<boat, missionaries, cannibals>>

other(b) == IF b = "east" THEN "west" ELSE "east"
safe(b) == missionaries[b] = 0 \/ missionaries[b] >= cannibals[b]

TypeOK ==
    /\ boat \in {"east", "west"}
    /\ missionaries \in [{"east", "west"} -> 0..3]
    /\ cannibals \in [{"east", "west"} -> 0..3]

Init ==
    /\ boat = "east"
    /\ missionaries = ("west" :> 0) @@ ("east" :> 3)
    /\ cannibals = ("west" :> 0) @@ ("east" :> 3)

Cross ==
    /\ \E m \in 0..2:
         /\ \E c \in 0..2:
              /\ 1 <= m + c /\ m + c <= 2
              /\ missionaries[boat] >= m /\ cannibals[boat] >= c
              /\ (missionaries[boat] - m = 0 \/ missionaries[boat] - m >= cannibals[boat] - c) = TRUE
              /\ (missionaries[other(boat)] + m = 0 \/ missionaries[other(boat)] + m >= cannibals[other(boat)] + c) = TRUE
              /\ Assert((missionaries[boat] - m) \in 0..3, "missionaries would leave its type")
              /\ LET new_cannibals == [cannibals EXCEPT ![boat] = cannibals[boat] - c][other(boat)] + c
                 IN  /\ Assert((cannibals[boat] - c) \in 0..3, "cannibals would leave its type")
                     /\ boat' = other(boat)
                     /\ missionaries' = [missionaries EXCEPT ![boat] = missionaries[boat] - m, ![other(boat)] = [missionaries EXCEPT ![boat] = missionaries[boat] - m][other(boat)] + m]
                     /\ cannibals' = [cannibals EXCEPT ![boat] = cannibals[boat] - c, ![other(boat)] = new_cannibals]

Next ==
    \/ Cross

Spec == Init /\ [][Next]_vars

\* nobody is eaten
nobody_is_eaten == safe("east") /\ safe("west")

\* everyone can cross
\* Possible if TLC finds this violated.
everyone_can_cross == TypeOK => ~(missionaries["west"] = 3 /\ cannibals["west"] = 3)
============================================================

---- missionaries.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT nobody_is_eaten

---- missionaries_everyone_can_cross.cfg: everyone can cross
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT everyone_can_cross
