-------------------- MODULE waiting --------------------
\* Waiting
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
\* The members of a bag, each with a number for every time it is there.
Copies(bag) ==
    UNION {UNION {{<<m, i>>: i \in 1..b[m]}: m \in DOMAIN b}: b \in {bag}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
Office == {"paris", "rome"}

VARIABLES n, got, line, heap, desk, tray, own, most, was_line, was_heap
vars == <<n, got, line, heap, desk, tray, own, most, was_line, was_heap>>

Copies_2(k) == Cardinality({i \in Copies(heap): LET m == i[1] IN m = [type |-> "Data", n |-> (IF k \in 0..2 THEN k ELSE Assert(FALSE, "n would leave its type"))]})
busy(s) == BagCardinality(tray[s]) > 0 \/ (\E m \in Elems(desk[s]): m # [type |-> "Stop"])
busy_2(s) == BagCardinality(tray[s]) > 0 \/ (\E m \in Elems(desk[s]): m # [type |-> "Stop"])

TypeOK ==
    /\ n \in 0..2
    /\ got \in BOOLEAN
    /\ Len(line) <= 2 /\ line \in Seq([type: {"Data"}, n: 0..2] \cup [type: {"Stop"}])
    /\ BagCardinality(heap) <= 2 /\ \A m \in DOMAIN heap: m \in [type: {"Data"}, n: 0..2] \cup [type: {"Stop"}]
    /\ \A c \in Office: Len(desk[c]) <= 1 /\ desk[c] \in Seq([type: {"Data"}, n: 0..2] \cup [type: {"Stop"}])
    /\ \A c \in Office: BagCardinality(tray[c]) <= 2 /\ \A m \in DOMAIN tray[c]: m \in 0..2
    /\ Len(own) <= 1 /\ own \in Seq([type: {"Data"}, n: 0..2] \cup [type: {"Stop"}])
    /\ most \in 0..2

Init ==
    /\ n = 0
    /\ got = FALSE
    /\ line = <<>>
    /\ heap = EmptyBag
    /\ desk = [self \in Office |-> <<>>]
    /\ tray = [self \in Office |-> EmptyBag]
    /\ own = <<>>
    /\ most = 0
    /\ was_line = line
    /\ was_heap = heap

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_line' = line
    /\ was_heap' = heap

Send ==
    /\ \E k \in 0..2:
         /\ n < 2
         /\ Assert((n + 1) \in 0..2, "n would leave its type")
         /\ BagCardinality(heap) < 2
         /\ Len(line) < 2
         /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Send"]
                test == event.kind = "step" /\ event.name = "Same" /\ event.actor = none
            IN  /\ n' = n + 1
                /\ line' = Append(line, [type |-> "Data", n |-> k])
                /\ heap' = heap (+) SetToBag({[type |-> "Data", n |-> k]})
                /\ most' = (IF test THEN Max({most, BagCardinality(tray["paris"])}) ELSE most)
                /\ UNCHANGED <<got, desk, tray, own>>
                /\ Record(<<event, [kind |-> "send", actor |-> none, id |-> none, channel |-> "heap", msg |-> [type |-> "Data", n |-> k]], [kind |-> "send", actor |-> none, id |-> none, channel |-> "line", msg |-> [type |-> "Data", n |-> k]]>>, FALSE)

Same ==
    /\ n < 2
    /\ Assert((n + 1) \in 0..2, "n would leave its type")
    /\ BagCardinality(tray["paris"]) < 2
    /\ Len(own) < 1
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Same"]
           test == event.kind = "step" /\ event.name = "Same" /\ event.actor = none
       IN  /\ n' = n + 1
           /\ tray' = [tray EXCEPT !["paris"] = tray["paris"] (+) SetToBag({1})]
           /\ own' = Append(own, [type |-> "Stop"])
           /\ most' = (IF test THEN Max({most, BagCardinality(tray["paris"] (+) SetToBag({1}))}) ELSE most)
           /\ UNCHANGED <<got, line, heap, desk>>
           /\ Record(<<event, [kind |-> "send", actor |-> none, id |-> none, channel |-> "tray", msg |-> 1], [kind |-> "send", actor |-> none, id |-> none, channel |-> "own", msg |-> [type |-> "Stop"]]>>, FALSE)

On_Data(self) ==
    /\ line # <<>>
    /\ LET msg == Head(line)
       IN  /\ msg.type = "Data"
           /\ Len(desk[self]) < 1
           /\ line' = Tail(line)
           /\ desk' = [desk EXCEPT ![self] = Append(desk[self], [type |-> "Data", n |-> msg.n])]
           /\ UNCHANGED <<n, got, heap, tray, own, most>>
           /\ Record(<<[kind |-> "receive", actor |-> "Office", id |-> self, channel |-> "line", msg |-> msg], [kind |-> "send", actor |-> "Office", id |-> self, channel |-> "desk", msg |-> [type |-> "Data", n |-> msg.n]]>>, FALSE)

On_k(self) ==
    /\ \E msg \in BagToSet(tray[self]):
         /\ got' = TRUE
         /\ tray' = [tray EXCEPT ![self] = tray[self] (-) SetToBag({msg})]
         /\ UNCHANGED <<n, line, heap, desk, own, most>>
         /\ Record(<<[kind |-> "receive", actor |-> "Office", id |-> self, channel |-> "tray", msg |-> msg]>>, FALSE)

On__(self) ==
    /\ desk[self] # <<>>
    /\ LET msg == Head(desk[self])
       IN  /\ got' = TRUE
           /\ desk' = [desk EXCEPT ![self] = Tail(desk[self])]
           /\ UNCHANGED <<n, line, heap, tray, own, most>>
           /\ Record(<<[kind |-> "receive", actor |-> "Office", id |-> self, channel |-> "desk", msg |-> msg]>>, FALSE)

On_m ==
    /\ \E msg \in BagToSet(heap):
         /\ Len(own) < 1
         /\ heap' = heap (-) SetToBag({msg})
         /\ own' = Append(own, msg)
         /\ UNCHANGED <<n, got, line, desk, tray, most>>
         /\ Record(<<[kind |-> "receive", actor |-> "Boss", id |-> 1, channel |-> "heap", msg |-> msg], [kind |-> "send", actor |-> "Boss", id |-> 1, channel |-> "own", msg |-> msg]>>, FALSE)

Boss_On__ ==
    /\ own # <<>>
    /\ LET msg == Head(own)
       IN  /\ got' = TRUE
           /\ own' = Tail(own)
           /\ UNCHANGED <<n, line, heap, desk, tray, most>>
           /\ Record(<<[kind |-> "receive", actor |-> "Boss", id |-> 1, channel |-> "own", msg |-> msg]>>, FALSE)

Duplicate ==
    /\ BagCardinality(heap) < 2
    /\ \E msg \in BagToSet(heap):
         /\ heap' = heap (+) SetToBag({msg})
         /\ UNCHANGED <<n, got, line, desk, tray, own, most>>
         /\ Record(<<>>, FALSE)

Next ==
    \/ Send
    \/ Same
    \/ \E self \in Office: On_Data(self)
    \/ \E self \in Office: On_k(self)
    \/ \E self \in Office: On__(self)
    \/ On_m
    \/ Boss_On__
    \/ Duplicate

Spec == Init /\ [][Next]_vars

\* tray: one at a time
tray_one_at_a_time == most <= 1

\* equal ones count
equal_ones_count == Copies_2(1) < 2

\* in order
in_order == line = <<>> \/ Head(line) # [type |-> "Data", n |-> 2] \/ Len(line) < 2

\* no order
no_order == \A a, b \in BagToSet(heap): a = b

\* sum
sum == Sum([i \in Copies(tray["rome"]) |-> LET k == i[1] IN k]) = 0

\* each
each ==
    /\ (busy("paris") => n < 3)
    /\ (busy_2("rome") => n < 3)

\* boss
boss == own = <<>> \/ own = <<[type |-> "Stop"]>> \/ own[1].n < 3

\* slowly
slowly == BagCardinality(heap) <= BagCardinality(was_heap) + 1

\* kept
kept == \A m \in Elems(was_line): m \in Elems(line) \/ desk["paris"] = <<m>> \/ desk["rome"] = <<m>>

\* values
values == {m.n: m \in {m \in BagToSet(heap): m # [type |-> "Stop"]}} \subseteq {0, 1, 2}

\* never two
\* Possible if TLC finds this violated.
never_two == TypeOK => ~(Len(line) = 2 /\ [type |-> "Stop"] \notin BagToSet(heap))
=======================================================

---- waiting.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT tray_one_at_a_time
INVARIANT equal_ones_count
INVARIANT in_order
INVARIANT no_order
INVARIANT sum
INVARIANT each
INVARIANT boss
INVARIANT slowly
INVARIANT kept
INVARIANT values

---- waiting_never_two.cfg: never two
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT never_two
