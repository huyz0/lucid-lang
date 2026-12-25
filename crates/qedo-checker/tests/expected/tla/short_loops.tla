-------------------- MODULE short_loops --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* The members of a set as a sequence.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE

VARIABLES lo, hi, l, s, x
vars == <<lo, hi, l, s, x>>

span(a, b) == a..b
rev(x_1) == LET s_1 == [i \in 1..Len(x_1) |-> i - 1] IN [i \in DOMAIN s_1 |-> LET i_1 == s_1[i] IN x_1[((Len(x_1) - 1) - i_1) + 1]]
evens(q) == {v \in q: v % 2 = 0}
size(q) == Cardinality(evens(q))

TypeOK ==
    /\ lo \in 0..3
    /\ hi \in 0..3
    /\ Len(l) <= 3 /\ l \in Seq(0..2)
    /\ s \in SUBSET (0..3)
    /\ x \in 0..30

Init ==
    /\ lo = 0
    /\ hi = 2
    /\ l = <<>>
    /\ s = {}
    /\ x = 0

Span ==
    /\ LET all == span(lo, hi)
       IN  /\ (0 \in all => Assert((0 + 0) \in 0..30, "x would leave its type"))
           /\ (1 \in all => Assert(((IF 0 \in all THEN 0 + 0 ELSE 0) + 1) \in 0..30, "x would leave its type"))
           /\ LET new_x == (IF 2 \in all THEN (IF 1 \in all THEN (IF 0 \in all THEN 0 + 0 ELSE 0) + 1 ELSE IF 0 \in all THEN 0 + 0 ELSE 0) + 2 ELSE IF 1 \in all THEN (IF 0 \in all THEN 0 + 0 ELSE 0) + 1 ELSE IF 0 \in all THEN 0 + 0 ELSE 0) + 3
              IN  /\ (2 \in all => Assert(((IF 1 \in all THEN (IF 0 \in all THEN 0 + 0 ELSE 0) + 1 ELSE IF 0 \in all THEN 0 + 0 ELSE 0) + 2) \in 0..30, "x would leave its type"))
                  /\ lo' = (lo + 1) % 4
                  /\ x' = (IF 3 \in all THEN new_x ELSE IF 2 \in all THEN (IF 1 \in all THEN (IF 0 \in all THEN 0 + 0 ELSE 0) + 1 ELSE IF 0 \in all THEN 0 + 0 ELSE 0) + 2 ELSE IF 1 \in all THEN (IF 0 \in all THEN 0 + 0 ELSE 0) + 1 ELSE IF 0 \in all THEN 0 + 0 ELSE 0)
                  /\ UNCHANGED <<hi, l, s>>

Rev ==
    /\ LET all == rev(l)
           new_x == IF (IF 1 <= Len(all) THEN IF 0 < 9 THEN (0 * 3) + all[1] ELSE 0 ELSE 0) < 9 THEN ((IF 1 <= Len(all) THEN IF 0 < 9 THEN (0 * 3) + all[1] ELSE 0 ELSE 0) * 3) + all[2] ELSE IF 1 <= Len(all) THEN IF 0 < 9 THEN (0 * 3) + all[1] ELSE 0 ELSE 0
       IN  /\ (1 <= Len(all) => Assert((IF 0 < 9 THEN (0 * 3) + all[1] ELSE 0) \in 0..30, "x would leave its type"))
           /\ LET new_x_1 == IF (IF 2 <= Len(all) THEN new_x ELSE IF 1 <= Len(all) THEN IF 0 < 9 THEN (0 * 3) + all[1] ELSE 0 ELSE 0) < 9 THEN ((IF 2 <= Len(all) THEN new_x ELSE IF 1 <= Len(all) THEN IF 0 < 9 THEN (0 * 3) + all[1] ELSE 0 ELSE 0) * 3) + all[3] ELSE IF 2 <= Len(all) THEN new_x ELSE IF 1 <= Len(all) THEN IF 0 < 9 THEN (0 * 3) + all[1] ELSE 0 ELSE 0
              IN  /\ (2 <= Len(all) => Assert(new_x \in 0..30, "x would leave its type"))
                  /\ l' = (IF Len(l) < 3 THEN Append(l, Len(l)) ELSE <<>>)
                  /\ x' = (IF 3 <= Len(all) THEN new_x_1 ELSE IF 2 <= Len(all) THEN new_x ELSE IF 1 <= Len(all) THEN IF 0 < 9 THEN (0 * 3) + all[1] ELSE 0 ELSE 0)
                  /\ UNCHANGED <<lo, hi, s>>

Twice ==
    /\ LET all == LET s_1 == Sorted(s, LAMBDA a, b: a < b) IN [i \in DOMAIN s_1 |-> LET v == s_1[i] IN v * 2]
       IN  /\ (1 <= Len(all) => Assert((0 + all[1]) \in 0..30, "x would leave its type"))
           /\ LET new_x == (IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[3]
              IN  /\ (2 <= Len(all) => Assert(((IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2]) \in 0..30, "x would leave its type"))
                  /\ LET new_x_1 == (IF 3 <= Len(all) THEN new_x ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[4]
                     IN  /\ (3 <= Len(all) => Assert(new_x \in 0..30, "x would leave its type"))
                         /\ s' = s \cup {lo}
                         /\ x' = (IF 4 <= Len(all) THEN new_x_1 ELSE IF 3 <= Len(all) THEN new_x ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0)
                         /\ UNCHANGED <<lo, hi, l>>

Pairs ==
    /\ LET all == LET s_1 == Sorted((evens(s)) \X (evens(s)), LAMBDA a, b: a[1] < b[1] \/ (a[1] = b[1] /\ a[2] < b[2])) IN [i \in DOMAIN s_1 |-> LET t == s_1[i] IN t[1] * t[2]]
       IN  /\ (1 <= Len(all) => Assert((0 + all[1]) \in 0..30, "x would leave its type"))
           /\ LET new_x == (IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[3]
              IN  /\ (2 <= Len(all) => Assert(((IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2]) \in 0..30, "x would leave its type"))
                  /\ LET new_x_1 == (IF 3 <= Len(all) THEN new_x ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[4]
                     IN  /\ (3 <= Len(all) => Assert(new_x \in 0..30, "x would leave its type"))
                         /\ LET new_x_2 == (IF 4 <= Len(all) THEN new_x_1 ELSE IF 3 <= Len(all) THEN new_x ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[5]
                            IN  /\ (4 <= Len(all) => Assert(new_x_1 \in 0..30, "x would leave its type"))
                                /\ \E new_x_3 \in {IF 6 <= Len(all) THEN (IF 5 <= Len(all) THEN new_x_2 ELSE IF 4 <= Len(all) THEN new_x_1 ELSE IF 3 <= Len(all) THEN new_x ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[6] ELSE none}:
                                     /\ (5 <= Len(all) => Assert(new_x_2 \in 0..30, "x would leave its type"))
                                     /\ \E new_x_4 \in {IF 7 <= Len(all) THEN (IF 6 <= Len(all) THEN new_x_3 ELSE IF 5 <= Len(all) THEN new_x_2 ELSE IF 4 <= Len(all) THEN new_x_1 ELSE IF 3 <= Len(all) THEN new_x ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[7] ELSE none}:
                                          /\ (6 <= Len(all) => Assert(new_x_3 \in 0..30, "x would leave its type"))
                                          /\ \E new_x_5 \in {IF 8 <= Len(all) THEN (IF 7 <= Len(all) THEN new_x_4 ELSE IF 6 <= Len(all) THEN new_x_3 ELSE IF 5 <= Len(all) THEN new_x_2 ELSE IF 4 <= Len(all) THEN new_x_1 ELSE IF 3 <= Len(all) THEN new_x ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[8] ELSE none}:
                                               /\ \E new_x_6 \in {IF 8 <= Len(all) THEN new_x_5 ELSE IF 7 <= Len(all) THEN new_x_4 ELSE IF 6 <= Len(all) THEN new_x_3 ELSE IF 5 <= Len(all) THEN new_x_2 ELSE IF 4 <= Len(all) THEN new_x_1 ELSE IF 3 <= Len(all) THEN new_x ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0}:
                                                    /\ \E new_x_7 \in {IF 8 <= Len(all) THEN new_x_5 ELSE IF 7 <= Len(all) THEN new_x_4 ELSE IF 6 <= Len(all) THEN new_x_3 ELSE IF 5 <= Len(all) THEN new_x_2 ELSE IF 4 <= Len(all) THEN new_x_1 ELSE IF 3 <= Len(all) THEN new_x ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + all[1] ELSE 0) + all[2] ELSE IF 1 <= Len(all) THEN 0 + all[1] ELSE 0}:
                                                         /\ (7 <= Len(all) => Assert(new_x_4 \in 0..30, "x would leave its type"))
                                                         /\ (8 <= Len(all) => Assert(new_x_5 \in 0..30, "x would leave its type"))
                                                         /\ (9 <= Len(all) => Assert((new_x_7 + all[9]) \in 0..30, "x would leave its type"))
                                                         /\ LET new_x_8 == (IF 10 <= Len(all) THEN (IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[10] ELSE IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[11]
                                                            IN  /\ (10 <= Len(all) => Assert(((IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[10]) \in 0..30, "x would leave its type"))
                                                                /\ LET new_x_9 == (IF 11 <= Len(all) THEN new_x_8 ELSE IF 10 <= Len(all) THEN (IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[10] ELSE IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[12]
                                                                   IN  /\ (11 <= Len(all) => Assert(new_x_8 \in 0..30, "x would leave its type"))
                                                                       /\ LET new_x_10 == (IF 12 <= Len(all) THEN new_x_9 ELSE IF 11 <= Len(all) THEN new_x_8 ELSE IF 10 <= Len(all) THEN (IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[10] ELSE IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[13]
                                                                          IN  /\ (12 <= Len(all) => Assert(new_x_9 \in 0..30, "x would leave its type"))
                                                                              /\ \E new_x_11 \in {IF 14 <= Len(all) THEN (IF 13 <= Len(all) THEN new_x_10 ELSE IF 12 <= Len(all) THEN new_x_9 ELSE IF 11 <= Len(all) THEN new_x_8 ELSE IF 10 <= Len(all) THEN (IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[10] ELSE IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[14] ELSE none}:
                                                                                   /\ (13 <= Len(all) => Assert(new_x_10 \in 0..30, "x would leave its type"))
                                                                                   /\ \E new_x_12 \in {IF 15 <= Len(all) THEN (IF 14 <= Len(all) THEN new_x_11 ELSE IF 13 <= Len(all) THEN new_x_10 ELSE IF 12 <= Len(all) THEN new_x_9 ELSE IF 11 <= Len(all) THEN new_x_8 ELSE IF 10 <= Len(all) THEN (IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[10] ELSE IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[15] ELSE none}:
                                                                                        /\ \E new_x_13 \in {IF 15 <= Len(all) THEN new_x_12 ELSE IF 14 <= Len(all) THEN new_x_11 ELSE IF 13 <= Len(all) THEN new_x_10 ELSE IF 12 <= Len(all) THEN new_x_9 ELSE IF 11 <= Len(all) THEN new_x_8 ELSE IF 10 <= Len(all) THEN (IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[10] ELSE IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7}:
                                                                                             /\ \E new_x_14 \in {IF 15 <= Len(all) THEN new_x_12 ELSE IF 14 <= Len(all) THEN new_x_11 ELSE IF 13 <= Len(all) THEN new_x_10 ELSE IF 12 <= Len(all) THEN new_x_9 ELSE IF 11 <= Len(all) THEN new_x_8 ELSE IF 10 <= Len(all) THEN (IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7) + all[10] ELSE IF 9 <= Len(all) THEN new_x_7 + all[9] ELSE new_x_7}:
                                                                                                  /\ (14 <= Len(all) => Assert(new_x_11 \in 0..30, "x would leave its type"))
                                                                                                  /\ (15 <= Len(all) => Assert(new_x_12 \in 0..30, "x would leave its type"))
                                                                                                  /\ LET new_hi == size(s) + size({1, 2})
                                                                                                     IN  /\ hi' = new_hi
                                                                                                         /\ x' = (IF 16 <= Len(all) THEN new_x_14 + all[16] ELSE new_x_14)
                                                                                                         /\ UNCHANGED <<lo, l, s>>

Next ==
    \/ Span
    \/ Rev
    \/ Twice
    \/ Pairs

Spec == Init /\ [][Next]_vars

\* x
\* Possible if TLC finds this violated.
x_2 == TypeOK => ~(x = 12)

\* rev
\* Possible if TLC finds this violated.
rev_2 == TypeOK => ~(x = 21)

\* size
size_2 == size(s) <= Cardinality(s)
===========================================================

---- short_loops.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT size_2

---- short_loops_x_2.cfg: x
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT x_2

---- short_loops_rev_2.cfg: rev
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT rev_2
