-------------------- MODULE types --------------------
\* Values
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Abs(n) == IF n < 0 THEN -n ELSE n
Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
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

VARIABLES p, pair, path, seen, best, shape, edges
vars == <<p, pair, path, seen, best, shape, edges>>

total == Sum([v \in seen |-> v])
match_line(s) == s # [type |-> "Empty"] /\ s # [type |-> "Dot", at |-> p]

TypeOK ==
    /\ p \in [x: 0..3, y: 0..3]
    /\ pair \in (0..3) \X BOOLEAN
    /\ Len(path) <= 3 /\ path \in Seq(0..3)
    /\ seen \in SUBSET (0..3)
    /\ best \in (0..3) \cup {none}
    /\ shape \in [type: {"Dot"}, at: [x: 0..3, y: 0..3]] \cup [type: {"Line"}, a: [x: 0..3, y: 0..3], b: [x: 0..3, y: 0..3]] \cup [type: {"Empty"}]
    /\ edges \in SUBSET ((0..3) \X (0..3))

Init ==
    /\ p = [x |-> 0, y |-> 0]
    /\ pair = <<0, FALSE>>
    /\ path = <<>>
    /\ seen = {}
    /\ best = none
    /\ shape = [type |-> "Empty"]
    /\ edges = {<<0, 1>>, <<1, 2>>}

Move ==
    /\ p.x < 3 /\ Len(path) < 3
    /\ LET pair_1 == pair
           new_shape == IF Len(Append(path, [p EXCEPT !.x = p.x + 1].x)) = 1 THEN [type |-> "Dot", at |-> [p EXCEPT !.x = p.x + 1]] ELSE [type |-> "Line", a |-> [x |-> 0, y |-> 0], b |-> [p EXCEPT !.x = p.x + 1]]
       IN  /\ p' = [p EXCEPT !.x = p.x + 1]
           /\ pair' = <<IF pair_1[1] < 3 THEN pair_1[1] + 1 ELSE 0, ~pair_1[2]>>
           /\ path' = Append(path, [p EXCEPT !.x = p.x + 1].x)
           /\ seen' = seen \cup {[p EXCEPT !.x = p.x + 1].x}
           /\ best' = Max(seen \cup {[p EXCEPT !.x = p.x + 1].x})
           /\ shape' = new_shape
           /\ UNCHANGED edges

Shrink ==
    /\ Len(path) > 1
    /\ path' = Tail(path)
    /\ seen' = seen \ {Min(seen)}
    /\ UNCHANGED <<p, pair, best, shape, edges>>

Next ==
    \/ Move
    \/ Shrink

Spec == Init /\ [][Next]_vars

\* first and last
first_and_last == Len(path) = 0 \/ Head(path) <= path[Len(path)]

\* best is the largest
best_is_the_largest == best = none \/ best = Max(seen)

\* sets
sets == seen \subseteq {0, 1, 2, 3} /\ seen \cap {9} = {} /\ seen \ seen = {} /\ seen \cup {0} # {}

\* builtins
builtins == Abs(-2) = 2 /\ Min({3, 1}) = 1 /\ 7 \div 2 = 3 /\ 7 % 2 = 1 /\ [i \in 1..(3 - 1) |-> 1 + i - 1] = <<1, 2>>

\* maps
maps == DOMAIN ((2 :> FALSE) @@ (1 :> TRUE)) = {1, 2} /\ (LET ks == Sorted(DOMAIN ((1 :> TRUE)), LAMBDA a_1, b_1: a_1 < b_1) IN [i \in DOMAIN ks |-> ((1 :> TRUE))[ks[i]]]) = <<TRUE>>

\* powerset
powerset == Cardinality(SUBSET {1, 2}) = 4

\* closure
closure == <<0, 2>> \in Closure(edges) /\ <<0, 2>> \in Closure(edges) /\ ~(<<2, 0>> \in Closure(edges))

\* counts
counts == Cardinality({v \in seen: v > 0}) <= 3 /\ total <= 6

\* comprehensions
comprehensions == {v * 2: v \in {v \in seen: v > 0}} \subseteq {2, 4, 6} /\ (LET s == path IN [i \in DOMAIN s |-> LET v == s[i] IN v + 1]) # <<9>> /\ [k \in seen |-> 0] = [k \in seen |-> 0]

\* some
\* Possible if TLC finds this violated.
some == TypeOK => ~(\E v \in seen: v = 3)

\* a line is drawn
\* Possible if TLC finds this violated.
a_line_is_drawn == TypeOK => ~match_line(shape)
=====================================================

---- types.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT first_and_last
INVARIANT best_is_the_largest
INVARIANT sets
INVARIANT builtins
INVARIANT maps
INVARIANT powerset
INVARIANT closure
INVARIANT counts
INVARIANT comprehensions

---- types_some.cfg: some
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT some

---- types_a_line_is_drawn.cfg: a line is drawn
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_line_is_drawn
