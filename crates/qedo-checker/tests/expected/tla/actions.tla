-------------------- MODULE actions --------------------
\* Actions
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, mode, hits
vars == <<x, mode, hits>>

TypeOK ==
    /\ x \in 0..6
    /\ mode \in {"low", "mid", "high"}
    /\ hits \in [{"low", "mid", "high"} -> 0..3]

Init ==
    /\ x = 0
    /\ mode = "low"
    /\ hits = [x_1 \in {"low", "mid", "high"} |-> 0]

Add ==
    /\ \E n \in {1, 2}:
         /\ LET y == x + n
            IN  /\ y <= 6
                /\ x' = y
                /\ mode' = (IF y < 2 THEN "low" ELSE IF y < 4 THEN "mid" ELSE "high")
                /\ UNCHANGED hits

Count ==
    /\ \E m \in {"low", "mid", "high"}:
         /\ hits[m] < 3 /\ m = mode
         /\ Assert([hits EXCEPT !["low"] = IF m = "low" THEN hits["low"] + 1 ELSE hits["low"], ![m] = IF m = "low" THEN [hits EXCEPT !["low"] = IF m = "low" THEN hits["low"] + 1 ELSE hits["low"]][m] ELSE IF TRUE THEN hits[m] + 1 ELSE hits[m]]["low"] <= 3, "too many")
         /\ Assert([hits EXCEPT !["low"] = IF m = "low" THEN hits["low"] + 1 ELSE hits["low"], ![m] = IF m = "low" THEN [hits EXCEPT !["low"] = IF m = "low" THEN hits["low"] + 1 ELSE hits["low"]][m] ELSE IF TRUE THEN hits[m] + 1 ELSE hits[m]]["mid"] <= 3, "too many")
         /\ hits' = [hits EXCEPT !["low"] = IF m = "low" THEN hits["low"] + 1 ELSE hits["low"], ![m] = IF m = "low" THEN [hits EXCEPT !["low"] = IF m = "low" THEN hits["low"] + 1 ELSE hits["low"]][m] ELSE IF TRUE THEN hits[m] + 1 ELSE hits[m]]
         /\ UNCHANGED <<x, mode>>

Reset ==
    /\ x = 6
    /\ x' = x - 6
    /\ mode' = "low"
    /\ UNCHANGED hits

Next ==
    \/ Add
    \/ Count
    \/ Reset

Spec == Init /\ [][Next]_vars

\* x stays in range
x_stays_in_range == 0 <= x /\ x <= 6

\* mode follows x
mode_follows_x == (mode = "high") = (x >= 4)

\* high is possible
\* Possible if TLC finds this violated.
high_is_possible == TypeOK => ~(mode = "high")

\* all counted
\* Possible if TLC finds this violated.
all_counted == TypeOK => ~(\A m \in {"low", "mid", "high"}: hits[m] = 3)
=======================================================

---- actions.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT x_stays_in_range
INVARIANT mode_follows_x

---- actions_high_is_possible.cfg: high is possible
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT high_is_possible

---- actions_all_counted.cfg: all counted
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT all_counted
