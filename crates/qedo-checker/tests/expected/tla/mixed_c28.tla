-------------------- MODULE mixed_c28 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

NameOrder == <<"red", "green">>
Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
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

VARIABLES rs, best, m
vars == <<rs, best, m>>

pickr(xs, c) == {r \in xs: r.c = c}
cost(r) == (r.n * 2) + (IF r.c = "red" THEN 1 ELSE 0)
cost_2(r) == (r.n * 2) + (IF r.c = "red" THEN 1 ELSE 0)

TypeOK ==
    /\ Len(rs) <= 2 /\ rs \in Seq([c: {"red", "green"}, n: 0..3])
    /\ best \in [c: {"red", "green"}, n: 0..3] \cup {none}
    /\ m \in [{"red", "green"} -> [c: {"red", "green"}, n: 0..3]]

Init ==
    /\ rs = <<[c |-> "red", n |-> 1], [c |-> "green", n |-> 2]>>
    /\ best = none
    /\ m = ("green" :> [c |-> "red", n |-> 1]) @@ ("red" :> [c |-> "red", n |-> 0])

A ==
    /\ LET a == Elems(rs)
       IN  /\ pickr(a, "red") # {}
           /\ \E r \in pickr(a, "red") \cup {m["red"]}:
                /\ LET new_rs == LET s == Sorted(DOMAIN [m EXCEPT ![r.c].n = Min({cost(r), 3})], LAMBDA a_1, b: Before(a_1, b)) IN [i \in DOMAIN s |-> LET k == s[i] IN [m EXCEPT ![r.c].n = Min({cost(r), 3})][k]]
                   IN  /\ rs' = new_rs
                       /\ best' = r
                       /\ m' = [m EXCEPT ![r.c].n = Min({cost(r), 3})]

B ==
    /\ \E c \in {"red", "green"}:
         /\ best # none /\ best.c # c
         /\ Assert(1 \in DOMAIN rs, "rs has no such place")
         /\ LET new_best == IF cost([rs EXCEPT ![1] = [best EXCEPT !.c = c]][2]) > cost_2([best EXCEPT !.c = c]) THEN [rs EXCEPT ![1] = [best EXCEPT !.c = c]][2] ELSE none
            IN  /\ rs' = [rs EXCEPT ![1] = [best EXCEPT !.c = c]]
                /\ best' = new_best
                /\ UNCHANGED m

D ==
    /\ LET r == [c |-> "green", n |-> Sum([i \in DOMAIN rs |-> LET x == rs[i] IN x.n]) % 4]
       IN  /\ \E test \in {\E x \in Elems(<<r, rs[1]>>): x.n = 3 /\ x.c = "red"}:
                /\ rs' = <<r, rs[1]>>
                /\ m' = (IF test THEN [x \in {"red", "green"} |-> IF x = "red" THEN <<r, rs[1]>>[1] ELSE <<r, rs[1]>>[2]] ELSE m)
                /\ UNCHANGED best

Next ==
    \/ A
    \/ B
    \/ D

Spec == Init /\ [][Next]_vars

\* a
\* Possible if TLC finds this violated.
a_2 == TypeOK => ~(best = [c |-> "green", n |-> 3])

\* b
b_2 == Sum([i \in DOMAIN rs |-> LET x == rs[i] IN cost(x)]) <= 14

\* c
c_2 == best = none \/ best \in {[c |-> x, n |-> best.n]: x \in {"red", "green"}}
=========================================================

---- mixed_c28.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT b_2
INVARIANT c_2

---- mixed_c28_a_2.cfg: a
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_2
