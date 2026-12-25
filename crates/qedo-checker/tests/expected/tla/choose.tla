-------------------- MODULE choose --------------------
\* Choose
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
\* The members of a set as a sequence.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE
\* The first element of a sequence that fits. SubSeq computes all elements.
First(seq, Fits(_)) ==
    CHOOSE x \in {
        s[CHOOSE i \in DOMAIN s: Fits(s[i]) /\ \A j \in 1..(i - 1): ~Fits(s[j])]:
            s \in {SubSeq(seq, 1, Len(seq))}}: TRUE
W == {"ana", "ben", "eve"}

VARIABLES First_2, left, picked, free, hold, turn, pc, last, was_picked, matched
vars == <<First_2, left, picked, free, hold, turn, pc, last, was_picked, matched>>

RECURSIVE climb(_)
above(k) == First([i \in 1..4 |-> i - 1], LAMBDA x: x >= k /\ (x % 2 = 0 \/ x = 3))
climb(k) == IF k = 3 THEN k ELSE climb(First([i \in 1..4 |-> i - 1], LAMBDA x: x > k))

TypeOK ==
    /\ First_2 \in 0..3
    /\ Len(left) <= 3 /\ left \in Seq(0..2)
    /\ picked \in {"red", "green", "blue"}
    /\ free \in SUBSET (0..3)
    /\ hold \in [0..1 -> W \cup {none}]
    /\ turn \in [W -> 0..2]

Init ==
    /\ First_2 = 0
    /\ left = <<2, 0, 1>>
    /\ picked = "red"
    /\ free = {0, 1, 2, 3}
    /\ hold = (1 :> none) @@ (0 :> none)
    /\ turn = [self \in W |-> 0]
    /\ pc = [self \in W |-> "start"]
    /\ last = [ended |-> FALSE]
    /\ was_picked = picked
    /\ matched = (IF First_2 = First(<<1, 2>>, LAMBDA x: TRUE) THEN {1} ELSE {})
    /\ First(<<1, 2, 3>>, LAMBDA x: x > 1) = 2

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [ended |-> FALSE]
    /\ was_picked' = picked
    /\ matched' = (IF First_2' = First(<<1, 2>>, LAMBDA x: TRUE) THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Take" /\ e.actor = "W") THEN {2} ELSE {}) \cup (IF 2 \in matched /\ First_2' = 3 THEN {3} ELSE {}) \cup (matched \cap {1}) \cup (matched \cap {2})

Up ==
    /\ First_2' = (IF First_2 < 3 THEN First([i \in 1..4 |-> i - 1], LAMBDA x: x > First_2) ELSE 0)
    /\ UNCHANGED <<left, picked, free, hold, turn, pc>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Up"]>>, FALSE)

Empty ==
    /\ First_2 = 3 /\ Cardinality(free) = 4
    /\ LET new_free == free \ {First(Sorted(free, LAMBDA a, b: a < b), LAMBDA x: TRUE)}
       IN  /\ \E new_free_1 \in {new_free \ {First(Sorted(new_free, LAMBDA a, b: a < b), LAMBDA x: TRUE)}}:
                /\ LET new_free_2 == new_free_1 \ {First(Sorted(new_free_1, LAMBDA a, b: a < b), LAMBDA x: TRUE)}
                   IN  /\ free' = {0, 1, 2, 3}
                       /\ UNCHANGED <<First_2, left, picked, hold, turn, pc>>
                       /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Empty"]>>, FALSE)

W_start(self) ==
    /\ pc[self] = "start"
    /\ turn[self] = First(<<2, 1>>, LAMBDA i: i \in Elems(left))
    /\ (\E q \in DOMAIN hold: hold[q] = none) = TRUE
    /\ LET h == First(Sorted(DOMAIN hold, LAMBDA a, b: a < b), LAMBDA q: hold[q] = none)
       IN  /\ hold' = [hold EXCEPT ![h] = self]
           /\ pc' = [pc EXCEPT ![self] = "back"]
           /\ UNCHANGED <<First_2, left, picked, free, turn>>
           /\ Record(<<[kind |-> "step", actor |-> "W", id |-> self, name |-> "start"]>>, FALSE)

W_back(self) ==
    /\ pc[self] = "back"
    /\ hold' = [hold EXCEPT ![0] = none, ![1] = none]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ UNCHANGED <<First_2, left, picked, free, turn>>
    /\ Record(<<[kind |-> "step", actor |-> "W", id |-> self, name |-> "back"]>>, FALSE)

W_process(self) ==
    \/ W_start(self)
    \/ W_back(self)

Take(self) ==
    /\ turn[self] < First([i \in 1..4 |-> i - 1], LAMBDA i_1: i_1 >= First_2)
    /\ picked' = First(<<"red", "green", "blue">>, LAMBDA c: c # picked /\ TRUE)
    /\ turn' = [turn EXCEPT ![self] = First(left, LAMBDA s: s # turn[self])]
    /\ UNCHANGED <<First_2, left, free, hold, pc>>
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
    /\ was_picked' = picked
    /\ UNCHANGED <<First_2, left, picked, free, hold, turn, pc, matched>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Up /\ ~ENABLED (Up /\ UNCHANGED vars))
    /\ WF_vars(Empty /\ ~ENABLED (Empty /\ UNCHANGED vars))
    /\ \A self \in W: WF_vars(W_process(self))
    /\ \A self \in W: WF_vars(Take(self) /\ ~ENABLED (Take(self) /\ UNCHANGED vars))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* calls
calls == above(First_2) = First_2 + (IF First_2 = 1 THEN 1 ELSE 0)

\* calls itself
calls_itself == climb(First_2) = 3

\* before
before == last.ended \/ was_picked = First(<<"red", "green", "blue">>, LAMBDA c: c = was_picked)

\* all
all == \A w \in W: First(left, LAMBDA x: x = turn[w]) = turn[w]

\* wrong
wrong == above(First_2) <= 2

\* copies
copies == First(<<"ana", "ben", "eve">>, LAMBDA w: turn[w] = 0 \/ w = "eve") # "ben"

\* never
never == 3 \notin matched

\* later
later == [](<>(First_2 = First([i \in 1..4 |-> i - 1], LAMBDA x: x > 1) /\ vars = vars))

\* keeps
keeps == [][First(left', LAMBDA x: x > 0) = First(left, LAMBDA x: x > 0)]_vars

\* constant records
constant_records == First(<<[n |-> 0, c |-> "green"], [n |-> 0, c |-> "blue"], [n |-> 1, c |-> "red"]>>, LAMBDA b: b.n <= First_2).c = "green"

\* a set in place
a_set_in_place == First(<<[n |-> 1, c |-> "blue"], [n |-> 2, c |-> "red"]>>, LAMBDA b: TRUE).n = 1

\* a long range
a_long_range == First([i \in 1..17 |-> i - 8], LAMBDA x: x > -First_2) = 1 - First_2

\* a set of many
a_set_of_many == First(Sorted({i * i: i \in 0..14}, LAMBDA a, b: a < b), LAMBDA x: x > 100) = 121

\* from two up
from_two_up == First([i \in 1..6 |-> i + 3], LAMBDA x: x > First_2 + 3) = First_2 + 4
======================================================

---- choose.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT calls
INVARIANT calls_itself
INVARIANT before
INVARIANT all
INVARIANT wrong
INVARIANT copies
INVARIANT never
INVARIANT constant_records
INVARIANT a_set_in_place
INVARIANT a_long_range
INVARIANT a_set_of_many
INVARIANT from_two_up
PROPERTY later
PROPERTY keeps
