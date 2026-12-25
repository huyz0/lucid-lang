-------------------- MODULE fold --------------------
\* Fold
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
\* The members of a set as a sequence.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE
\* The last of the results: each comes from the one before and an element.
Fold(seq, start, Step(_, _)) ==
    CHOOSE x \in {
        LET f[i \in 0..Len(s)] ==
            IF i = 0 THEN start ELSE CHOOSE y \in {Step(t, s[i]): t \in {f[i - 1]}}: TRUE
        IN  f[Len(s)]: s \in {SubSeq(seq, 1, Len(seq))}}: TRUE
W == {"ana", "ben"}

VARIABLES Fold_2, s, t, free, turn, pc, last, was_s, was_t
vars == <<Fold_2, s, t, free, turn, pc, last, was_s, was_t>>

RECURSIVE tree(_)
down(k) == Fold(Sorted(1..k, LAMBDA a, b: a < b), <<>>, LAMBDA r, i: <<i>> \o r)
tree(k) == IF k = 0 THEN 1 ELSE Fold(Sorted(0..(k - 1), LAMBDA a, b: a < b), 0, LAMBDA r, i: r + tree(i))
total(items) == Fold(items, <<0, none>>, LAMBDA r, x: <<r[1] + x, x>>)

TypeOK ==
    /\ Fold_2 \in 0..3
    /\ Len(s) <= 3 /\ s \in Seq(0..2)
    /\ t \in [n: 0..9, by: W \cup {none}]
    /\ free \in SUBSET (0..3)
    /\ turn \in [W -> 0..2]

Init ==
    /\ Fold_2 = 0
    /\ s = <<2, 0, 1>>
    /\ t = [n |-> 0, by |-> none]
    /\ free = {0, 1, 2, 3}
    /\ turn = [self \in W |-> 0]
    /\ pc = [self \in W |-> "start"]
    /\ last = [ended |-> FALSE]
    /\ was_s = s
    /\ was_t = t
    /\ Fold(<<1, 2, 3>>, 1, LAMBDA x, x_1: x * x_1) = 6

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [ended |-> FALSE]
    /\ was_s' = s
    /\ was_t' = t

Up ==
    /\ Fold_2' = (IF Fold_2 < 3 THEN Fold(<<1, 2, 3>>, Fold_2, LAMBDA x, i: IF x < 3 THEN x + (i % 2) ELSE x) ELSE 0)
    /\ UNCHANGED <<s, t, free, turn, pc>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Up"]>>, FALSE)

Empty ==
    /\ Fold_2 = 3 /\ Cardinality(free) = 4
    /\ LET new_free == Fold(Sorted(free, LAMBDA a, b: a < b), free, LAMBDA f, x: IF Cardinality(f) > 2 - 1 THEN IF Cardinality(f) > 1 THEN f \ {x} ELSE f \cup {1} ELSE f)
       IN  /\ \E new_free_1 \in {Fold(Sorted(new_free, LAMBDA a, b: a < b), new_free, LAMBDA f, x: IF Cardinality(f) > 2 - 2 THEN IF Cardinality(f) > 1 THEN f \ {x} ELSE f \cup {2} ELSE f)}:
                /\ Assert(new_free \in SUBSET (0..3), "free would leave its type")
                /\ Assert(new_free_1 \in SUBSET (0..3), "free would leave its type")
                /\ free' = {0, 1, 2, 3}
                /\ UNCHANGED <<Fold_2, s, t, turn, pc>>
                /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Empty"]>>, FALSE)

W_start(self) ==
    /\ pc[self] = "start"
    /\ (Fold(s, FALSE, LAMBDA t_1, x: IF x > 0 THEN t_1 \/ x = turn[self] ELSE t_1)) = TRUE
    /\ s' = Fold(s, <<>>, LAMBDA r, x: <<x>> \o r)
    /\ pc' = [pc EXCEPT ![self] = "back"]
    /\ UNCHANGED <<Fold_2, t, free, turn>>
    /\ Record(<<[kind |-> "step", actor |-> "W", id |-> self, name |-> "start"]>>, FALSE)

W_back(self) ==
    /\ pc[self] = "back"
    /\ t' = [t EXCEPT !.n = Fold(s, t.n, LAMBDA t_1, x: (t_1 + x) % 4)]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ UNCHANGED <<Fold_2, s, free, turn>>
    /\ Record(<<[kind |-> "step", actor |-> "W", id |-> self, name |-> "back"]>>, FALSE)

W_process(self) ==
    \/ W_start(self)
    \/ W_back(self)

Take(self) ==
    /\ Fold(<<"ana", "ben">>, 0, LAMBDA sum, w: sum + turn[w]) < 3
    /\ LET new_t == Fold(<<"ana", "ben">>, t, LAMBDA b, w: IF [turn EXCEPT ![self] = Min({turn[self] + 1, 2})][w] > 0 THEN [n |-> Min({b.n + [turn EXCEPT ![self] = Min({turn[self] + 1, 2})][w], 9}), by |-> w] ELSE b)
       IN  /\ t' = new_t
           /\ turn' = [turn EXCEPT ![self] = Min({turn[self] + 1, 2})]
           /\ UNCHANGED <<Fold_2, s, free, pc>>
           /\ Record(<<[kind |-> "step", actor |-> "W", id |-> self, name |-> "Take"]>>, FALSE)

Next ==
    \/ Up
    \/ Empty
    \/ \E self \in W: W_process(self)
    \/ \E self \in W: Take(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in W: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [ended |-> TRUE]
    /\ was_s' = s
    /\ was_t' = t
    /\ UNCHANGED <<Fold_2, s, t, free, turn, pc>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Up /\ ~ENABLED (Up /\ UNCHANGED vars))
    /\ WF_vars(Empty /\ ~ENABLED (Empty /\ UNCHANGED vars))
    /\ \A self \in W: WF_vars(W_process(self))
    /\ \A self \in W: WF_vars(Take(self) /\ ~ENABLED (Take(self) /\ UNCHANGED vars))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* calls
calls == Len(down(Fold_2)) = Fold_2 /\ (Fold_2 = 0 \/ down(Fold_2)[1] = Fold_2)

\* calls itself
calls_itself == tree(Fold_2) = (IF Fold_2 = 0 THEN 1 ELSE IF Fold_2 = 1 THEN 1 ELSE IF Fold_2 = 2 THEN 2 ELSE 4)

\* two results
two_results == total(s)[1] = 3 /\ total(s)[2] # none

\* before
before == last.ended \/ was_t.n <= Fold(was_s, was_t.n, LAMBDA m, x: Max({m, x}))

\* all
all == \A w \in W: turn[Fold(<<"ana", "ben">>, w, LAMBDA r, v: IF turn[v] >= turn[r] THEN v ELSE r)] >= turn[w]

\* wrong
wrong == Fold(<<"ana", "ben">>, 0, LAMBDA r, w: r + turn[w]) <= 2

\* a map
a_map == Fold(s, [i \in 0..2 |-> 0], LAMBDA m, x: [i \in 0..2 |-> m[i] + (IF i = x THEN 1 ELSE 0)]) = [i \in 0..2 |-> 1]

\* later
later == [](<>(Fold_2 = Fold(<<1, 2>>, 0, LAMBDA x, i: i) /\ vars = vars))

\* keeps
keeps == [][Fold(s', 0, LAMBDA x, i: x + i) = Fold(s, 0, LAMBDA x, i: x + i)]_vars

\* a kind that shows late
a_kind_that_shows_late == Fold(<<"ana", "ben">>, none, LAMBDA x, w: IF turn[w] = 2 THEN w ELSE x) # "ben"

\* nested
nested == Fold(<<1, 2, 3>>, 0, LAMBDA x, i: Fold(s, x, LAMBDA y, j: (x + y) + j)) >= 0

\* sets
sets == Fold(s, {}, LAMBDA x, i: x \cup {i}) = {0, 1, 2}

\* a map from nothing
a_map_from_nothing == Fold(s, <<>>, LAMBDA m, x: IF x < Fold_2 THEN [i \in 1..2 |-> x] ELSE m) # (2 :> 2) @@ (1 :> 2)

\* pairs
pairs == Fold(Sorted((free) \X (free), LAMBDA a, b: a[1] < b[1] \/ (a[1] = b[1] /\ a[2] < b[2])), 0, LAMBDA n, t_1: IF t_1[1] < t_1[2] THEN n + 1 ELSE n) = 6
====================================================

---- fold.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT calls
INVARIANT calls_itself
INVARIANT two_results
INVARIANT before
INVARIANT all
INVARIANT wrong
INVARIANT a_map
INVARIANT a_kind_that_shows_late
INVARIANT nested
INVARIANT sets
INVARIANT a_map_from_nothing
INVARIANT pairs
PROPERTY later
PROPERTY keeps
