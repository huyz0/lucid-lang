-------------------- MODULE whole_numbers --------------------
\* Whole numbers
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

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
    /\ IF (total + 1) \in -3..3
       THEN /\ IF (by_flag[total + 1 > 0] + 1) \in -3..3
               THEN /\ IF (pair.left - 1) \in -3..3
                       THEN /\ IF <<both[1] + 1, ~both[2]>> \in (-3..3) \X BOOLEAN
                               THEN /\ total' = total + 1
                                    /\ by_flag' = [by_flag EXCEPT ![total + 1 > 0] = by_flag[total + 1 > 0] + 1]
                                    /\ pair' = [pair EXCEPT !.left = pair.left - 1]
                                    /\ both' = <<both[1] + 1, ~both[2]>>
                                    /\ UNCHANGED <<log, last_one, msg>>
                               ELSE UNCHANGED vars
                       ELSE UNCHANGED vars
               ELSE UNCHANGED vars
       ELSE UNCHANGED vars

Note ==
    /\ Len(log) < 2
    /\ Assert(Len(Append(log, total * 2)) <= 2 /\ Append(log, total * 2) \in Seq(Int), "log would leave its type")
    /\ IF Len(Append(log, total * 2)) <= 2 /\ Append(log, total * 2) \in Seq(-3..3)
       THEN /\ IF (total * (-2)) \in (-3..3) \cup {none}
               THEN /\ IF [type |-> "Add", n |-> total] \in [type: {"Add"}, n: -3..3] \cup [type: {"Stop"}]
                       THEN /\ log' = Append(log, total * 2)
                            /\ last_one' = total * (-2)
                            /\ msg' = [type |-> "Add", n |-> total]
                            /\ UNCHANGED <<total, by_flag, pair, both>>
                       ELSE UNCHANGED vars
               ELSE UNCHANGED vars
       ELSE UNCHANGED vars

Next ==
    \/ Grow
    \/ Note

Spec == Init /\ [][Next]_vars

\* total is counted
total_is_counted == total = by_flag[TRUE] + by_flag[FALSE]

\* sides mirror
sides_mirror == pair.left = -both[1]

\* logs are even
logs_are_even == \A n_1 \in Elems(log): n_1 % 2 = 0

\* half
half == Quot(-3, 2) = -1 /\ (-3) % 2 = 1
=============================================================

---- whole_numbers.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT total_is_counted
INVARIANT sides_mirror
INVARIANT logs_are_even
INVARIANT half
