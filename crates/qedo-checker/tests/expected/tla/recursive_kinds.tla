-------------------- MODULE recursive_kinds --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

NameOrder == <<"a", "b", "c", "d">>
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

VARIABLES edges, n
vars == <<edges, n>>

RECURSIVE up(_)
RECURSIVE has(_)
RECURSIVE much(_)
RECURSIVE reach(_)
RECURSIVE before(_)
RECURSIVE twos(_)
RECURSIVE total(_)
RECURSIVE later(_)
RECURSIVE even(_)
RECURSIVE grow(_, _)
RECURSIVE send_(_, _)
RECURSIVE names(_)
up(k) == IF k > 0 THEN Append(up(k - 1), k) ELSE <<>>
has(k) == k = 0 \/ ~has(k - 1) \/ k \in Elems(up(k))
much(k) == IF k = 0 THEN 0 ELSE much(k - 1) + (IF has(k) THEN 1 ELSE 5)
reach(k) == IF k = 0 THEN {"a"} ELSE reach(k - 1) \cup {y \in {"a", "b", "c", "d"}: \E x \in reach(k - 1): <<x, y>> \in edges}
before(k) == IF k > 0 THEN <<k>> \o before(k - 1) ELSE <<0>>
size(k) == IF k = 0 THEN 0 ELSE Len(up(k - 1)) + 1
twos(k) == IF k = 0 THEN {1} ELSE {x * 2: x \in twos(k - 1)}
total(k) == IF k = 0 THEN 1 ELSE Sum([x \in {total(k - 1), (10 * k) + 1} |-> x])
all_have == TRUE
later(k) == IF k = 0 THEN has(2) ELSE later(k - 1)
odd(k) == IF k = 0 THEN FALSE ELSE even(k - 1)
even(k) == IF k = 0 THEN TRUE ELSE odd(k - 1)
grow(r, k) == IF k = 0 THEN r ELSE grow([n |-> (IF (r.n + 1) \in 0..9 THEN r.n + 1 ELSE Assert(FALSE, "n would leave its type")), on_ |-> ~r.on_], k - 1)
send_(m, k) == IF k = 0 THEN m ELSE send_([type |-> "Got", n |-> (IF (k + 1) \in 0..9 THEN k + 1 ELSE Assert(FALSE, "n would leave its type"))], k - 1)
names(k) == IF k = 0 THEN <<"a", {}>> ELSE <<Sorted({"a", "b", "c", "d"} \ {names(k - 1)[1]}, LAMBDA a, b: Before(b, a))[1], names(k - 1)[2] \cup {k}>>

TypeOK ==
    /\ edges \in SUBSET ({"a", "b", "c", "d"} \X {"a", "b", "c", "d"})
    /\ n \in 0..3

Init ==
    /\ edges = {<<"a", "b">>}
    /\ n = 0

Add ==
    /\ \E e \in {<<"b", "c">>, <<"c", "d">>}:
         /\ edges' = edges \cup {e}
         /\ n' = (n + 1) % 4

Next ==
    \/ Add

Spec == Init /\ [][Next]_vars

\* much
much_2 == much(n) = n

\* reach
\* Possible if TLC finds this violated.
reach_2 == TypeOK => ~("d" \in reach(3))

\* up
up_2 == up(n) = [i \in 1..((n + 1) - 1) |-> 1 + i - 1]

\* before
before_2 == Len(before(n)) = n + 1 /\ before(n)[1] = n

\* size
size_2 == size(n) = n

\* twos
twos_2 == \A x \in twos(n): x \in {1, 2, 4, 8}

\* total
total_2 == total(n) = <<1, 12, 33, 64>>[n + 1]

\* has
has_2 == has(n)

\* all have
all_have_2 == all_have

\* later
later_2 == later(n)

\* even
even_2 == even(n) = (n % 2 = 0)

\* grow
grow_2 == grow([n |-> 0, on_ |-> TRUE], n).n = n

\* send
send == send_([type |-> "Lost"], n) = (IF n = 0 THEN [type |-> "Lost"] ELSE [type |-> "Got", n |-> 2])

\* names
names_2 == Cardinality(names(n)[2]) = n
===============================================================

---- recursive_kinds.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT much_2
INVARIANT up_2
INVARIANT before_2
INVARIANT size_2
INVARIANT twos_2
INVARIANT total_2
INVARIANT has_2
INVARIANT all_have_2
INVARIANT later_2
INVARIANT even_2
INVARIANT grow_2
INVARIANT send
INVARIANT names_2

---- recursive_kinds_reach_2.cfg: reach
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT reach_2
