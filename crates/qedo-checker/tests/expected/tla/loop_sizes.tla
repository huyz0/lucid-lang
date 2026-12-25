-------------------- MODULE loop_sizes --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE

VARIABLES s, l, m, n
vars == <<s, l, m, n>>

TypeOK ==
    /\ s \in SUBSET (0..2)
    /\ Len(l) <= 2 /\ l \in Seq(0..1)
    /\ m \in [{"a", "b"} -> 0..2]
    /\ n \in 0..9

Init ==
    /\ s = {1}
    /\ l = <<1>>
    /\ m = [x \in {"a", "b"} |-> 1]
    /\ n = 0

Set ==
    /\ n = 0
    /\ (1 \in 1..Cardinality(s) => Assert((n + 1) \in 0..9, "n would leave its type"))
    /\ LET new_n == (IF 2 \in 1..Cardinality(s) THEN (IF 1 \in 1..Cardinality(s) THEN n + 1 ELSE n) + 2 ELSE IF 1 \in 1..Cardinality(s) THEN n + 1 ELSE n) + 3
       IN  /\ (2 \in 1..Cardinality(s) => Assert(((IF 1 \in 1..Cardinality(s) THEN n + 1 ELSE n) + 2) \in 0..9, "n would leave its type"))
           /\ n' = (IF 3 \in 1..Cardinality(s) THEN new_n ELSE IF 2 \in 1..Cardinality(s) THEN (IF 1 \in 1..Cardinality(s) THEN n + 1 ELSE n) + 2 ELSE IF 1 \in 1..Cardinality(s) THEN n + 1 ELSE n)
           /\ UNCHANGED <<s, l, m>>

Map ==
    /\ n = 0
    /\ LET all == [i \in 1..Cardinality(DOMAIN m) |-> i - 1]
       IN  /\ (1 <= Len(all) => Assert((n + all[1]) \in 0..9, "n would leave its type"))
           /\ n' = (IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN n + all[1] ELSE n) + all[2] ELSE IF 1 <= Len(all) THEN n + all[1] ELSE n)
           /\ UNCHANGED <<s, l, m>>

Count ==
    /\ n = 0
    /\ LET all == 1..Cardinality({x \in s: x # 1})
       IN  /\ (1 \in all => Assert((n + 1) \in 0..9, "n would leave its type"))
           /\ (2 \in all => Assert(((IF 1 \in all THEN n + 1 ELSE n) + 2) \in 0..9, "n would leave its type"))
           /\ n' = (IF 3 \in all THEN (IF 2 \in all THEN (IF 1 \in all THEN n + 1 ELSE n) + 2 ELSE IF 1 \in all THEN n + 1 ELSE n) + 3 ELSE IF 2 \in all THEN (IF 1 \in all THEN n + 1 ELSE n) + 2 ELSE IF 1 \in all THEN n + 1 ELSE n)
           /\ UNCHANGED <<s, l, m>>

Pairs ==
    /\ n = 0
    /\ LET all == 1..Cardinality({<<i, i_1>> \in (DOMAIN l) \X (DOMAIN l): LET x == l[i] y == l[i_1] IN x = y})
       IN  /\ (1 \in all => Assert((n + 1) \in 0..9, "n would leave its type"))
           /\ (2 \in all => Assert(((IF 1 \in all THEN n + 1 ELSE n) + 2) \in 0..9, "n would leave its type"))
           /\ LET new_n == (IF 3 \in all THEN (IF 2 \in all THEN (IF 1 \in all THEN n + 1 ELSE n) + 2 ELSE IF 1 \in all THEN n + 1 ELSE n) + 3 ELSE IF 2 \in all THEN (IF 1 \in all THEN n + 1 ELSE n) + 2 ELSE IF 1 \in all THEN n + 1 ELSE n) + 4
              IN  /\ (3 \in all => Assert(((IF 2 \in all THEN (IF 1 \in all THEN n + 1 ELSE n) + 2 ELSE IF 1 \in all THEN n + 1 ELSE n) + 3) \in 0..9, "n would leave its type"))
                  /\ n' = (IF 4 \in all THEN new_n ELSE IF 3 \in all THEN (IF 2 \in all THEN (IF 1 \in all THEN n + 1 ELSE n) + 2 ELSE IF 1 \in all THEN n + 1 ELSE n) + 3 ELSE IF 2 \in all THEN (IF 1 \in all THEN n + 1 ELSE n) + 2 ELSE IF 1 \in all THEN n + 1 ELSE n)
                  /\ UNCHANGED <<s, l, m>>

Few ==
    /\ n = 0
    /\ LET all == {Cardinality(s), 1, Min({Len(l), 1})}
       IN  /\ (0 \in all => Assert((n + 0) \in 0..9, "n would leave its type"))
           /\ (1 \in all => Assert(((IF 0 \in all THEN n + 0 ELSE n) + 1) \in 0..9, "n would leave its type"))
           /\ LET new_n == (IF 2 \in all THEN (IF 1 \in all THEN (IF 0 \in all THEN n + 0 ELSE n) + 1 ELSE IF 0 \in all THEN n + 0 ELSE n) + 2 ELSE IF 1 \in all THEN (IF 0 \in all THEN n + 0 ELSE n) + 1 ELSE IF 0 \in all THEN n + 0 ELSE n) + 3
              IN  /\ (2 \in all => Assert(((IF 1 \in all THEN (IF 0 \in all THEN n + 0 ELSE n) + 1 ELSE IF 0 \in all THEN n + 0 ELSE n) + 2) \in 0..9, "n would leave its type"))
                  /\ n' = (IF 3 \in all THEN new_n ELSE IF 2 \in all THEN (IF 1 \in all THEN (IF 0 \in all THEN n + 0 ELSE n) + 1 ELSE IF 0 \in all THEN n + 0 ELSE n) + 2 ELSE IF 1 \in all THEN (IF 0 \in all THEN n + 0 ELSE n) + 1 ELSE IF 0 \in all THEN n + 0 ELSE n)
                  /\ UNCHANGED <<s, l, m>>

Back ==
    /\ s' = {0, 2}
    /\ n' = 0
    /\ UNCHANGED <<l, m>>

Next ==
    \/ Set
    \/ Map
    \/ Count
    \/ Pairs
    \/ Few
    \/ Back

Spec == Init /\ [][Next]_vars

\* n
\* Possible if TLC finds this violated.
n_2 == TypeOK => ~(n = 3)
==========================================================

---- loop_sizes.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- loop_sizes_n_2.cfg: n
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT n_2
