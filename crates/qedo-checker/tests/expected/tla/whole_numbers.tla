-------------------- MODULE whole_numbers --------------------
\* Whole numbers
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q
Elems(s) == {s[i]: i \in DOMAIN s}

VARIABLES total, log, by_flag, pair, both, last_one, msg
vars == <<total, log, by_flag, pair, both, last_one, msg>>

TypeOK ==
    /\ total \in Int
    /\ Len(log) <= 2 /\ log \in Seq(Int)
    /\ by_flag \in [BOOLEAN -> Int]
    /\ pair \in [left: Int, right: BOOLEAN]
    /\ both \in Int \X BOOLEAN
    /\ last_one \in Int \cup {none}
    /\ msg \in [type: {"Add"}, n: Int] \cup [type: {"Stop"}]

Init ==
    /\ total = 0
    /\ log = <<>>
    /\ by_flag = (FALSE :> 0) @@ (TRUE :> 0)
    /\ pair = [left |-> 0, right |-> TRUE]
    /\ both = <<0, FALSE>>
    /\ last_one = none
    /\ msg = [type |-> "Stop"]

Grow ==
    /\ total' = total + 1
    /\ by_flag' = [by_flag EXCEPT ![total + 1 > 0] = by_flag[total + 1 > 0] + 1]
    /\ pair' = [pair EXCEPT !.left = pair.left - 1]
    /\ both' = <<both[1] + 1, ~both[2]>>
    /\ UNCHANGED <<log, last_one, msg>>

Note ==
    /\ Len(log) < 2
    /\ log' = Append(log, total * 2)
    /\ last_one' = total * (-2)
    /\ msg' = [type |-> "Add", n |-> total]
    /\ UNCHANGED <<total, by_flag, pair, both>>

Next ==
    \/ Grow
    \/ Note

Spec == Init /\ [][Next]_vars

\* `int` is only explored from -3 to 3.
InBounds ==
    /\ total \in -3..3
    /\ Len(log) <= 2 /\ log \in Seq(-3..3)
    /\ by_flag \in [BOOLEAN -> -3..3]
    /\ pair \in [left: -3..3, right: BOOLEAN]
    /\ both \in (-3..3) \X BOOLEAN
    /\ last_one \in (-3..3) \cup {none}
    /\ msg \in [type: {"Add"}, n: -3..3] \cup [type: {"Stop"}]
IntBound == InBounds'

\* total is counted
total_is_counted == InBounds => total = by_flag[TRUE] + by_flag[FALSE]

\* sides mirror
sides_mirror == InBounds => pair.left = -both[1]

\* logs are even
logs_are_even == InBounds => (\A n \in Elems(log): n % 2 = 0)

\* half
half == InBounds => (Quot(-3, 2) = -1 /\ (-3) % 2 = 1)
=============================================================

---- whole_numbers.cfg
SPECIFICATION Spec
CONSTANT none = none
ACTION_CONSTRAINT IntBound
INVARIANT TypeOK
INVARIANT total_is_counted
INVARIANT sides_mirror
INVARIANT logs_are_even
INVARIANT half
