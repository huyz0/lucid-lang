-------------------- MODULE nested --------------------
\* Nested
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

NameOrder == <<"small", "large", "ana", "ben">>
Abs(n) == IF n < 0 THEN -n ELSE n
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
RECURSIVE Closure(_)
Closure(set) ==
    CHOOSE C \in {
        IF p[2] \subseteq p[1] THEN p[1] ELSE Closure(p[1] \cup p[2]):
            p \in {
                <<R, {<<q[1][1], q[2][2]>>: q \in {q \in R \X R: q[1][2] = q[2][1]}}>>:
                    R \in {set}}}: TRUE

VARIABLES shelf, by_name, spans, bag, deep, links, step, maybe, groups
vars == <<shelf, by_name, spans, bag, deep, links, step, maybe, groups>>

total(l) == Sum([i_1 \in DOMAIN [i \in 1..Len(l) |-> i - 1] |-> LET i_2 == [i \in 1..Len(l) |-> i - 1][i_1] IN l[i_2 + 1]])
twice(l) == l \o l

TypeOK ==
    /\ (Len(shelf.items) <= 2 /\ shelf.items \in Seq([type: {"Box"}, size: {"small", "large"}, count: 0..2] \cup [type: {"Paper"}])) /\ shelf.owner \in {"ana", "ben"}
    /\ DOMAIN by_name = {"ana", "ben"} /\ (\A k \in DOMAIN by_name: Len(by_name[k]) <= 2 /\ by_name[k] \in Seq(0..3))
    /\ Len(spans) <= 2 /\ spans \in Seq((0..3) \X {"small", "large"})
    /\ bag \in [0..1 -> ([type: {"Box"}, size: {"small", "large"}, count: 0..2] \cup [type: {"Paper"}]) \cup {none}]
    /\ Len(deep) <= 2 /\ (\A i \in DOMAIN deep: Len(deep[i]) <= 2 /\ deep[i] \in Seq(0..1))
    /\ links \in SUBSET ({"ana", "ben"} \X {"ana", "ben"})
    /\ step \in -2..2
    /\ maybe \in ((0..2) \X BOOLEAN) \cup {none}
    /\ groups \in [{"ana", "ben"} -> SUBSET {"small", "large"}]

Init ==
    /\ shelf = [items |-> <<[type |-> "Box", size |-> "small", count |-> 1], [type |-> "Paper"]>>, owner |-> "ana"]
    /\ by_name = ("ben" :> <<>>) @@ ("ana" :> <<1>>)
    /\ spans = <<<<0, "small">>>>
    /\ bag = (1 :> [type |-> "Paper"]) @@ (0 :> none)
    /\ deep = <<<<0>>, <<>>>>
    /\ links = {<<"ana", "ben">>}
    /\ step = 1
    /\ maybe = none
    /\ groups = ("ben" :> {}) @@ ("ana" :> {"small"})

Move ==
    /\ LET new_shelf == Tail(shelf.items) \o <<[type |-> "Box", size |-> IF shelf.items[1].size = "small" THEN "large" ELSE "small", count |-> (shelf.items[1].count + 1) % 3]>>
           new_shelf_1 == IF [shelf EXCEPT !.items = IF shelf.items[1].type = "Box" THEN new_shelf ELSE IF shelf.items[1].type = "Paper" THEN Tail(shelf.items) \o <<[type |-> "Paper"]>> ELSE shelf.items].owner = "ana" THEN "ben" ELSE "ana"
       IN  /\ (shelf.items[1].type = "Box" => Assert(Len(new_shelf) <= 2 /\ new_shelf \in Seq([type: {"Box"}, size: {"small", "large"}, count: 0..2] \cup [type: {"Paper"}]), "shelf would leave its type"))
           /\ ((~(shelf.items[1].type = "Box") /\ shelf.items[1].type = "Paper") => Assert(Len((Tail(shelf.items) \o <<[type |-> "Paper"]>>)) <= 2 /\ (Tail(shelf.items) \o <<[type |-> "Paper"]>>) \in Seq([type: {"Box"}, size: {"small", "large"}, count: 0..2] \cup [type: {"Paper"}]), "shelf would leave its type"))
           /\ shelf' = [shelf EXCEPT !.items = IF shelf.items[1].type = "Box" THEN new_shelf ELSE IF shelf.items[1].type = "Paper" THEN Tail(shelf.items) \o <<[type |-> "Paper"]>> ELSE shelf.items, !.owner = new_shelf_1]
           /\ UNCHANGED <<by_name, spans, bag, deep, links, step, maybe, groups>>

Count ==
    /\ LET old == by_name[shelf.owner]
       IN  /\ Assert((Len(old) % 2) + 1 \in DOMAIN deep, "deep has no such place")
           /\ by_name' = [by_name EXCEPT ![shelf.owner] = <<Min({total(old) + 1, 3})>> \o (IF Len(old) = 2 THEN <<>> ELSE <<0>>)]
           /\ spans' = (IF Len(spans) < 2 THEN spans \o <<<<Len(old), "large">>>> ELSE <<<<3, "small">>>>)
           /\ deep' = [deep EXCEPT ![(Len(old) % 2) + 1] = LET s == old IN [i \in DOMAIN s |-> LET x == s[i] IN x % 2]]
           /\ maybe' = <<IF step < 1 THEN step + 2 ELSE 1, step > 0>>
           /\ UNCHANGED <<shelf, bag, links, step, groups>>

Turn ==
    /\ bag' = [bag EXCEPT ![(IF step < 0 THEN 1 ELSE -2) % 2] = shelf.items[1], ![1] = IF (IF step < 0 THEN 1 ELSE -2) = 1 THEN none ELSE [type |-> "Box", size |-> "small", count |-> 0]]
    /\ links' = links \cup {<<b, a>>: <<a, b>> \in {<<a, b>> \in ({"ana", "ben"}) \X ({"ana", "ben"}): a # b}}
    /\ step' = (IF step < 0 THEN 1 ELSE -2)
    /\ groups' = [groups EXCEPT ![shelf.owner] = {s \in {"small", "large"}: s # "small" \/ (IF step < 0 THEN 1 ELSE -2) > 0}]
    /\ UNCHANGED <<shelf, by_name, spans, deep, maybe>>

Next ==
    \/ Move
    \/ Count
    \/ Turn

Spec == Init /\ [][Next]_vars

\* owner has numbers
owner_has_numbers == \A n \in Elems(by_name[shelf.owner]): n \in 0..3

\* starts as given
starts_as_given == shelf = [items |-> <<[type |-> "Box", size |-> "small", count |-> 1], [type |-> "Paper"]>>, owner |-> "ana"]

\* divides
divides == Quot(5, step) \in {5, -2} /\ 5 % Abs(step) \in {0, 1} /\ Quot(-5, step) >= -5

\* lists add
lists_add == twice(<<1, 2>>) = <<1, 2, 1, 2>> /\ Len(twice(by_name["ana"])) = 2 * Len(by_name["ana"])

\* joined
joined == Len(by_name["ana"] \o by_name["ben"]) <= 4

\* maps are equal
\* Possible if TLC finds this violated.
maps_are_equal == TypeOK => ~(by_name = ("ben" :> <<>>) @@ ("ana" :> <<2, 0>>))

\* boxes
\* Possible if TLC finds this violated.
boxes == TypeOK => ~(bag[0] = [type |-> "Box", size |-> "large", count |-> 2])

\* a pair
\* Possible if TLC finds this violated.
a_pair == TypeOK => ~(maybe = <<1, TRUE>>)

\* flat
flat == \A l \in Elems(deep): \A x \in Elems(l): x < 2

\* round trip
round_trip == step > 0 \/ <<"ben", "ana">> \in Closure(links)

\* smaller
smaller == Min({step, 1}) <= Max({step, 1}) /\ Abs(step) # 0

\* keys
keys == DOMAIN by_name = {"ana", "ben"} /\ {Len(l): l \in Elems(LET ks == Sorted(DOMAIN by_name, LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN ks |-> by_name[ks[i]]])} \subseteq 0..2

\* pairs of names
pairs_of_names == Cardinality({<<a, b>> \in ({"ana", "ben"}) \X ({"ana", "ben"}): a # b}) = 2

\* sum of pairs
sum_of_pairs == Sum([<<a, b>> \in (0..1) \X (0..1) |-> a * b]) = 1

\* sorted
sorted == (LET s == SelectSeq(<<0, 1, 2>>, LAMBDA n: n > 0) IN [i \in DOMAIN s |-> LET n_1 == s[i] IN n_1 * 2]) = <<2, 4>>

\* pairs sorted
pairs_sorted == (LET s == Sorted((0..1) \X (0..1), LAMBDA a, b: a[1] < b[1] \/ (a[1] = b[1] /\ a[2] < b[2])) IN [i \in DOMAIN s |-> LET t == s[i] IN t[1] + t[2]]) = <<0, 1, 1, 2>>

\* map of doubles
map_of_doubles == [k \in {n % 2: n \in 0..3} |-> LET n_2 == CHOOSE n \in 0..3: n % 2 = k /\ \A n_1 \in 0..3: n_1 % 2 = k => ~(n < n_1) IN n_2] = (1 :> 3) @@ (0 :> 2)

\* tuple size
tuple_size == (\E s \in Elems(spans): s[2] = "small" \/ s[1] = 1) \/ Len(spans) = 2

\* a set of names
a_set_of_names == (groups["ana"] \cup groups["ben"]) \ {"small"} \subseteq {"large"}

\* with and without
with_and_without == ({"small"} \cup {"large"}) \ {"small"} = {"large"}

\* names come in order
names_come_in_order == Sorted({"ana", "ben"}, LAMBDA a, b: Before(a, b))[1] = "ana" /\ Sorted({"ana", "ben"}, LAMBDA a, b: Before(b, a))[1] = "ben" /\ Max({1, step}) >= 1

\* none is not a pair
none_is_not_a_pair == maybe = none \/ maybe[1] <= 2
======================================================

---- nested.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT owner_has_numbers
INVARIANT divides
INVARIANT lists_add
INVARIANT joined
INVARIANT flat
INVARIANT round_trip
INVARIANT smaller
INVARIANT keys
INVARIANT pairs_of_names
INVARIANT sum_of_pairs
INVARIANT sorted
INVARIANT pairs_sorted
INVARIANT map_of_doubles
INVARIANT tuple_size
INVARIANT a_set_of_names
INVARIANT with_and_without
INVARIANT names_come_in_order
INVARIANT none_is_not_a_pair
PROPERTY starts_as_given

---- nested_maps_are_equal.cfg: maps are equal
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT maps_are_equal

---- nested_boxes.cfg: boxes
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT boxes

---- nested_a_pair.cfg: a pair
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_pair
