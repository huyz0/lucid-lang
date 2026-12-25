-------------------- MODULE mixed_c06 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES x, b, s, m, c, matched
vars == <<x, b, s, m, c, matched>>

TypeOK ==
    /\ x \in 0..3
    /\ b \in BOOLEAN
    /\ BagCardinality(s) <= 2 /\ \A m_1 \in DOMAIN s: m_1 \in {"go", "halt", "odd"}
    /\ Len(m) <= 2 /\ m \in Seq([type: {"A"}, k: 0..1] \cup [type: {"N"}] \cup [type: {"Z"}])
    /\ c \in 0..3

Init ==
    /\ x = 0
    /\ b = FALSE
    /\ s = EmptyBag
    /\ m = <<>>
    /\ c = 0
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "P2" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "R" /\ e.id = 1 /\ e.channel \in {"m"} /\ e.msg.type = "A" /\ e.msg.k = 0) THEN {2} ELSE {})

P1 ==
    /\ \E v \in {"go", "halt", "odd"}:
         /\ BagCardinality(s) < 2
         /\ s' = s (+) SetToBag({v})
         /\ UNCHANGED <<x, b, m, c>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "P1"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "s", msg |-> v]>>, FALSE)

P2 ==
    /\ \E v \in {0, 1}:
         /\ Len(m) < 2
         /\ m' = Append(m, [type |-> "A", k |-> v])
         /\ UNCHANGED <<x, b, s, c>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "P2"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "m", msg |-> [type |-> "A", k |-> v]]>>, FALSE)

P3 ==
    /\ \E v \in {[type |-> "N"], [type |-> "Z"]}:
         /\ Len(m) < 2
         /\ m' = Append(m, v)
         /\ UNCHANGED <<x, b, s, c>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "P3"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "m", msg |-> v]>>, FALSE)

On_go ==
    /\ \E msg \in BagToSet(s):
         /\ msg = "go"
         /\ ~b
         /\ LET event == [kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "s", msg |-> msg]
                test == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "N"
                test_1 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "A"
                test_2 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"s"} /\ event.msg = "go"
            IN  /\ b' = TRUE
                /\ s' = s (-) SetToBag({msg})
                /\ c' = (IF test_2 THEN 0 ELSE IF test_1 THEN Min({(IF test THEN 3 ELSE c) + event.msg.k, 2}) ELSE IF test THEN 3 ELSE c)
                /\ UNCHANGED <<x, m>>
                /\ Record(<<event>>, FALSE)

On_halt ==
    /\ \E msg \in BagToSet(s):
         /\ msg = "halt"
         /\ LET event == [kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "s", msg |-> msg]
                test == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "N"
                test_1 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "A"
                test_2 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"s"} /\ event.msg = "go"
            IN  /\ x' = Min({x + 1, 3})
                /\ s' = s (-) SetToBag({msg})
                /\ c' = (IF test_2 THEN 0 ELSE IF test_1 THEN Min({(IF test THEN 3 ELSE c) + event.msg.k, 2}) ELSE IF test THEN 3 ELSE c)
                /\ UNCHANGED <<b, m>>
                /\ Record(<<event>>, FALSE)

On_odd ==
    /\ \E msg \in BagToSet(s):
         /\ msg = "odd"
         /\ LET event == [kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "s", msg |-> msg]
                test == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "N"
                test_1 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "A"
                test_2 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"s"} /\ event.msg = "go"
            IN  /\ b' = FALSE
                /\ s' = s (-) SetToBag({msg})
                /\ c' = (IF test_2 THEN 0 ELSE IF test_1 THEN Min({(IF test THEN 3 ELSE c) + event.msg.k, 2}) ELSE IF test THEN 3 ELSE c)
                /\ UNCHANGED <<x, m>>
                /\ Record(<<event>>, FALSE)

On_A ==
    /\ m # <<>>
    /\ LET msg == Head(m)
       IN  /\ msg.type = "A"
           /\ msg.k = 1
           /\ b
           /\ LET event == [kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "m", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "N"
                  test_1 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "A"
                  test_2 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"s"} /\ event.msg = "go"
              IN  /\ x' = Max({x - 1, 0})
                  /\ m' = Tail(m)
                  /\ c' = (IF test_2 THEN 0 ELSE IF test_1 THEN Min({(IF test THEN 3 ELSE c) + event.msg.k, 2}) ELSE IF test THEN 3 ELSE c)
                  /\ UNCHANGED <<b, s>>
                  /\ Record(<<event>>, FALSE)

On_Z ==
    /\ m # <<>>
    /\ LET msg == Head(m)
       IN  /\ msg.type = "Z"
           /\ LET event == [kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "m", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "N"
                  test_1 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"m"} /\ event.msg.type = "A"
                  test_2 == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"s"} /\ event.msg = "go"
              IN  /\ x' = 0
                  /\ m' = Tail(m)
                  /\ c' = (IF test_2 THEN 0 ELSE IF test_1 THEN Min({(IF test THEN 3 ELSE c) + event.msg.k, 2}) ELSE IF test THEN 3 ELSE c)
                  /\ UNCHANGED <<b, s>>
                  /\ Record(<<event>>, FALSE)

Ignore ==
    /\ \E msg \in BagToSet(s):
         /\ msg = "halt"
         /\ s' = s (-) SetToBag({msg})
         /\ UNCHANGED <<x, b, m, c>>
         /\ Record(<<>>, FALSE)

R_Ignore ==
    /\ m # <<>>
    /\ LET msg == Head(m)
       IN  /\ (msg.type = "N" \/ msg.type = "A")
           /\ m' = Tail(m)
           /\ UNCHANGED <<x, b, s, c>>
           /\ Record(<<>>, FALSE)

Next ==
    \/ P1
    \/ P2
    \/ P3
    \/ On_go
    \/ On_halt
    \/ On_odd
    \/ On_A
    \/ On_Z
    \/ Ignore
    \/ R_Ignore

\* A run may stop where none of these is possible.
FairStep ==
    \/ P1
    \/ P2
    \/ On_go
    \/ On_halt
    \/ On_odd
    \/ On_A
    \/ On_Z
    \/ Ignore
    \/ R_Ignore

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(P1 /\ ~ENABLED (P1 /\ UNCHANGED vars))
    /\ WF_vars(P2 /\ ~ENABLED (P2 /\ UNCHANGED vars))
    /\ WF_vars(On_go)
    /\ WF_vars(On_halt)
    /\ WF_vars(On_odd)
    /\ WF_vars(On_A)
    /\ WF_vars(On_Z)
    /\ WF_vars(Ignore)
    /\ WF_vars(R_Ignore)

Spec == Init /\ [][Next]_vars /\ Fairness

\* w: ig
w_ig == c < 3

\* e
e_2 == [](<>(x = 0))

\* f
\* Possible if TLC finds this violated.
f == TypeOK => ~(x = 3)

\* g
g == 2 \notin matched
=========================================================

---- mixed_c06.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT w_ig
INVARIANT g
PROPERTY e_2

---- mixed_c06_f.cfg: f
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT f
