-------------------- MODULE same_names --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

NameOrder == <<"a", "b">>
Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
\* The members of a set as a sequence.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE

VARIABLES s, up, bids, top, some_f, was_up
vars == <<s, up, bids, top, some_f, was_up>>

both(k, m) == m[k] + Sum([i_1 \in DOMAIN (LET ks == Sorted(DOMAIN m, LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN ks |-> m[ks[i]]]) |-> LET n == (LET ks == Sorted(DOMAIN m, LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN ks |-> m[ks[i]]])[i_1] IN n])

TypeOK ==
    /\ s \in SUBSET (0..3)
    /\ up \in [{"a", "b"} -> BOOLEAN]
    /\ bids \in [{"a", "b"} -> [{"a", "b"} -> 0..2]]
    /\ top \in 0..9
    /\ some_f \in SUBSET (0..3)

Init ==
    /\ s = {1, 2}
    /\ up = [x \in {"a", "b"} |-> TRUE]
    /\ bids = [x \in {"a", "b"} |-> [x_1 \in {"a", "b"} |-> 1]]
    /\ top = 0
    /\ some_f \in {{x_1 \in 0..x: x_1 > 0}: x \in 0..1}
    /\ was_up = up

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_up' = up

Add ==
    /\ \E x \in 0..3:
         /\ LET new_top == Min({9, Cardinality(DOMAIN [k_3 \in {k_1 \div 2: k_1 \in {k \in s \cup {x}: k > 0}} |-> LET k_4 == CHOOSE k_1 \in {k \in s \cup {x}: k > 0}: k_1 \div 2 = k_3 /\ \A k_2 \in {k \in s \cup {x}: k > 0}: k_2 \div 2 = k_3 => ~(k_1 < k_2) IN k_4])})
            IN  /\ s' = s \cup {x}
                /\ top' = new_top
                /\ UNCHANGED <<up, bids, some_f>>
                /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Add"]>>, FALSE)

Fail ==
    /\ \E x \in {"a", "b"}:
         /\ up[x]
         /\ LET new_top == LET n_1 == Cardinality({m \in {"a", "b"}: [up EXCEPT ![x] = FALSE][m]}) m_1 == Cardinality({n \in {"a", "b"}: ~[up EXCEPT ![x] = FALSE][n]}) IN IF [up EXCEPT ![x] = FALSE]["a"] THEN n_1 + m_1 ELSE n_1
            IN  /\ up' = [up EXCEPT ![x] = FALSE]
                /\ top' = new_top
                /\ UNCHANGED <<s, bids, some_f>>
                /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Fail"]>>, FALSE)

Bid ==
    /\ \E k \in {"a", "b"}:
         /\ \E x \in {"a", "b"}:
              /\ LET new_top == both(IF [bids EXCEPT ![k][x] = (bids[k][x] + 1) % 3][k][x] > 1 THEN Sorted({"a", "b"} \ {"b"}, LAMBDA a, b: Before(a, b))[1] ELSE "b", [k_1 \in {"a", "b"} |-> [bids EXCEPT ![k][x] = (bids[k][x] + 1) % 3][k_1]["a"]])
                 IN  /\ bids' = [bids EXCEPT ![k][x] = (bids[k][x] + 1) % 3]
                     /\ top' = new_top
                     /\ UNCHANGED <<s, up, some_f>>
                     /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Bid"]>>, FALSE)

Next ==
    \/ Add
    \/ Fail
    \/ Bid

Spec == Init /\ [][Next]_vars

\* computed
computed == Cardinality(DOMAIN [k_3 \in {k_1 \div 2: k_1 \in {k \in s: k > 0}} |-> LET k_4 == CHOOSE k_1 \in {k \in s: k > 0}: k_1 \div 2 = k_3 /\ \A k_2 \in {k \in s: k > 0}: k_2 \div 2 = k_3 => ~(k_1 < k_2) IN k_4]) <= 2

\* filtered
filtered == Cardinality(DOMAIN [k_3 \in {k \div 2: k \in {k \in s: \E k_1 \in s: k_1 > 2}} |-> LET k_4 == CHOOSE k \in {k \in s: \E k_1 \in s: k_1 > 2}: k \div 2 = k_3 /\ \A k_1 \in {k_1 \in s: \E k_2 \in s: k_2 > 2}: k_1 \div 2 = k_3 => ~(k < k_1) IN k_4]) <= 2

\* key
key == Cardinality(DOMAIN [k_1 \in {i \div 2: i \in {k \in s: k > 0}} |-> LET i_2 == CHOOSE i \in {k \in s: k > 0}: i \div 2 = k_1 /\ \A i_1 \in {k \in s: k > 0}: i_1 \div 2 = k_1 => ~(i < i_1) IN i_2]) <= 2

\* rows
rows == Max(Elems(LET ks_1 == Sorted(DOMAIN [k \in {"a", "b"} |-> Max(Elems(LET ks == Sorted(DOMAIN bids[k], LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN ks |-> bids[k][ks[i]]]))], LAMBDA a, b: Before(a, b)) IN [i_1 \in DOMAIN ks_1 |-> [k \in {"a", "b"} |-> Max(Elems(LET ks == Sorted(DOMAIN bids[k], LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN ks |-> bids[k][ks[i]]]))][ks_1[i_1]]])) <= 2

\* was
was == (LET n_1 == Cardinality({m \in {"a", "b"}: was_up[m]}) m_1 == Cardinality({n \in {"a", "b"}: ~was_up[n]}) IN IF was_up["a"] THEN n_1 + m_1 ELSE n_1) <= 4

\* f
f_2 == Cardinality(some_f) <= 1

\* plain
plain == Cardinality(DOMAIN [k \in {k \in s: k > 0} |-> 1]) = Cardinality({k + 1: k \in {k \in s: k > 0}})
==========================================================

---- same_names.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT computed
INVARIANT filtered
INVARIANT key
INVARIANT rows
INVARIANT was
INVARIANT f_2
INVARIANT plain
