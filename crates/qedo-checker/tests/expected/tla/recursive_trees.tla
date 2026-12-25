-------------------- MODULE recursive_trees --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

NameOrder == <<"a", "b", "c">>
\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q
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

VARIABLES kids, done, total
vars == <<kids, done, total>>

RECURSIVE ready(_)
RECURSIVE size(_)
RECURSIVE leaf(_)
RECURSIVE wins(_)
RECURSIVE depth(_)
RECURSIVE lowest(_)
RECURSIVE below(_)
RECURSIVE order(_)
RECURSIVE pairs(_)
RECURSIVE label(_)
RECURSIVE halves(_)
RECURSIVE ends(_)
RECURSIVE mex(_)
ready(x) == \A y \in kids[x]: y \in done /\ ready(y)
size(x) == 1 + Sum([y \in kids[x] |-> size(y)])
leaf(x) == ~(\E y \in kids[x]: leaf(y) \/ y = x)
wins(x) == Cardinality({y \in kids[x]: ~wins(y)}) > 0
depth(x) == Max({0} \cup {depth(y) + 1: y \in kids[x]})
lowest(x) == Min(Elems(<<3>> \o (LET s == Sorted(kids[x], LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN s |-> LET y == s[i] IN lowest(y) - 1])))
below(x) == {x} \cup {z \in {"a", "b", "c"}: \E y \in kids[x]: z \in below(y)}
order(x) == <<x>> \o SelectSeq(<<"a", "b", "c">>, LAMBDA y: \E z \in kids[x]: y \in Elems(order(z)))
pairs(x) == <<x, Len(LET s == Sorted(kids[x], LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN s |-> LET y == s[i] IN pairs(y)])>>
label(x) == [y \in {"a", "b", "c"} |-> IF y \in kids[x] THEN label(y)[y] + 1 ELSE 0]
halves(k) == IF k < 2 THEN <<k>> ELSE halves(Quot(k, 2)) \o halves(k - Quot(k, 2))
ends(k) == IF k = 0 THEN {0} ELSE (ends(k - 1) \ ends(k - 1)) \cup {k}
mex(k) == Min({j \in 0..3: j \notin {mex(k - i): i \in {i \in 1..2: i <= k}}})

TypeOK ==
    /\ kids \in [{"a", "b", "c"} -> SUBSET {"a", "b", "c"}]
    /\ done \in SUBSET {"a", "b", "c"}
    /\ total \in 0..9

Init ==
    /\ kids = ("c" :> {}) @@ ("b" :> {"c"}) @@ ("a" :> {"b", "c"})
    /\ done = {}
    /\ total = 0

Finish_2 ==
    /\ \E x \in {"a", "b", "c"}:
         /\ x \notin done /\ ready(x)
         /\ done' = done \cup {x}
         /\ total' = size(x)
         /\ UNCHANGED kids

Cut ==
    /\ kids' = [kids EXCEPT !["b"] = {}]
    /\ UNCHANGED <<done, total>>

Next ==
    \/ Finish_2
    \/ Cut

\* The run may stop here, so this is no deadlock.
Ended == done = {"a", "b", "c"}
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Finish_2 /\ ~ENABLED (Finish_2 /\ UNCHANGED vars))
    /\ WF_vars(Cut /\ ~ENABLED (Cut /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* small
small == total <= 4

\* all
all == <>(done = {"a", "b", "c"})

\* leaf
leaf_2 == leaf("c")

\* wins
wins_2 == wins("a") /\ ~wins("c")

\* depth
depth_2 == depth("a") = (IF "c" \in kids["b"] THEN 2 ELSE 1)

\* lowest
lowest_2 == lowest("a") = 3 - depth("a")

\* below
below_2 == below("a") = {"a", "b", "c"}

\* order
order_2 == Len(order("b")) = size("b")

\* pairs
pairs_2 == pairs("a") = <<"a", 2>>

\* label
label_2 == label("a")["b"] = 1

\* halves
halves_2 == Len(halves(5)) = 5

\* ends
ends_2 == ends(3) = {3}

\* mex
mex_2 == mex(3) = 0
===============================================================

---- recursive_trees.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT small
INVARIANT leaf_2
INVARIANT wins_2
INVARIANT depth_2
INVARIANT lowest_2
INVARIANT below_2
INVARIANT order_2
INVARIANT pairs_2
INVARIANT label_2
INVARIANT halves_2
INVARIANT ends_2
INVARIANT mex_2
PROPERTY all
