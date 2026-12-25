-------------------- MODULE possible_messages --------------------
\* Possible messages
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Office == {"paris", "rome"}

VARIABLES n, chosen, got, line, tray, last, was_got, was_tray
vars == <<n, chosen, got, line, tray, last, was_got, was_tray>>

Can_Office_Pass(self) ==
    /\ got[self] > 0
    /\ BagCardinality(tray["rome"]) < 1
free(s) == Can_Office_Pass(s)
Receives_Office_On(self, Fits(_)) ==
    /\ line # <<>>
    /\ LET msg_1 == Head(line)
       IN  /\ msg_1.type = "Data"
           /\ (LET now == Min({msg_1.n + 1, 2}) IN now = now)
           /\ Fits([kind |-> "receive", actor |-> "Office", id |-> self, channel |-> "line", msg |-> msg_1])
Receives_Office_On_2(self, Fits(_)) ==
    /\ \E msg_1 \in BagToSet(tray[self]):
         /\ (\A q \in Office: BagCardinality([tray EXCEPT ![self] = tray[self] (-) SetToBag({msg_1})][q]) < 1)
         /\ Fits([kind |-> "receive", actor |-> "Office", id |-> self, channel |-> "tray", msg |-> msg_1])
told(k) == (Receives_Office_On("rome", LAMBDA e: e.kind = "receive" /\ e.actor = "Office" /\ e.id = "rome" /\ e.channel \in {"line"} /\ e.msg.type = "Data" /\ e.msg.n = k) \/ Receives_Office_On_2("rome", LAMBDA e: e.kind = "receive" /\ e.actor = "Office" /\ e.id = "rome" /\ e.channel \in {"line"} /\ e.msg.type = "Data" /\ e.msg.n = k))
Sends_Office_Pass(self, Fits(_)) ==
    /\ got[self] > 0
    /\ BagCardinality(tray["rome"]) < 1
    /\ Fits([kind |-> "send", actor |-> "Office", id |-> self, channel |-> "tray", msg |-> got[self]])
Sends_Office_On(self, Fits(_)) ==
    /\ \E msg_1 \in BagToSet(tray[self]):
         /\ (\A q \in Office: BagCardinality([tray EXCEPT ![self] = tray[self] (-) SetToBag({msg_1})][q]) < 1)
         /\ Fits([kind |-> "send", actor |-> "Office", id |-> self, channel |-> "tray", msg |-> 0])
Was_Can_Office_Pass(self) ==
    /\ was_got[self] > 0
    /\ BagCardinality(was_tray["rome"]) < 1

TypeOK ==
    /\ n \in 0..2
    /\ chosen \in {"paris", "rome"}
    /\ got \in [Office -> 0..2]
    /\ Len(line) <= 1 /\ line \in Seq([type: {"Data"}, n: 0..2] \cup [type: {"Stop"}])
    /\ \A c \in Office: BagCardinality(tray[c]) <= 1 /\ \A m \in DOMAIN tray[c]: m \in 0..2

Init ==
    /\ n = 0
    /\ chosen = "paris"
    /\ got = [self \in Office |-> 0]
    /\ line = <<>>
    /\ tray = [self \in Office |-> EmptyBag]
    /\ last = [events |-> <<>>]
    /\ was_got = got
    /\ was_tray = tray

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ was_got' = got
    /\ was_tray' = tray

Turn ==
    /\ chosen' = (IF chosen = "paris" THEN "rome" ELSE "paris")
    /\ UNCHANGED <<n, got, line, tray>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Turn"]>>, FALSE)

Next_2 ==
    /\ n < 2
    /\ n' = n + 1
    /\ UNCHANGED <<chosen, got, line, tray>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Next"]>>, FALSE)

Tell ==
    /\ IF n = 0
       THEN /\ Assert([type |-> "Data", n |-> n * 2] \in [type: {"Data"}, n: 0..2] \cup [type: {"Stop"}], "a message would leave its type")
            /\ Len(line) < 1
            /\ line' = Append(line, [type |-> "Data", n |-> n * 2])
            /\ UNCHANGED <<n, chosen, got, tray>>
            /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Tell"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "line", msg |-> [type |-> "Data", n |-> n * 2]]>>, FALSE)
       ELSE /\ IF TRUE
               THEN /\ Len(line) < 1
                    /\ n' = 0
                    /\ line' = Append(line, [type |-> "Stop"])
                    /\ UNCHANGED <<chosen, got, tray>>
                    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Tell"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "line", msg |-> [type |-> "Stop"]]>>, FALSE)
               ELSE /\ UNCHANGED <<n, chosen, got, line, tray>>
                    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Tell"]>>, FALSE)

Pass(self) ==
    /\ got[self] > 0
    /\ BagCardinality(tray["rome"]) < 1
    /\ got' = [got EXCEPT ![self] = 0]
    /\ tray' = [tray EXCEPT !["rome"] = tray["rome"] (+) SetToBag({got[self]})]
    /\ UNCHANGED <<n, chosen, line>>
    /\ Record(<<[kind |-> "step", actor |-> "Office", id |-> self, name |-> "Pass"], [kind |-> "send", actor |-> "Office", id |-> self, channel |-> "tray", msg |-> got[self]]>>, FALSE)

On_Data(self) ==
    /\ line # <<>>
    /\ LET msg == Head(line)
       IN  /\ msg.type = "Data"
           /\ got' = [got EXCEPT ![self] = Min({msg.n + 1, 2})]
           /\ line' = Tail(line)
           /\ UNCHANGED <<n, chosen, tray>>
           /\ Record(<<[kind |-> "receive", actor |-> "Office", id |-> self, channel |-> "line", msg |-> msg]>>, FALSE)

On_k(self) ==
    /\ \E msg \in BagToSet(tray[self]):
         /\ (\A q \in Office: BagCardinality([tray EXCEPT ![self] = tray[self] (-) SetToBag({msg})][q]) < 1)
         /\ got' = [got EXCEPT ![self] = 0]
         /\ tray' = [q \in Office |-> [tray EXCEPT ![self] = tray[self] (-) SetToBag({msg})][q] (+) SetToBag({0})]
         /\ UNCHANGED <<n, chosen, line>>
         /\ Record(<<[kind |-> "receive", actor |-> "Office", id |-> self, channel |-> "tray", msg |-> msg], [kind |-> "send", actor |-> "Office", id |-> self, channel |-> "tray", msg |-> 0]>>, FALSE)

Next ==
    \/ Turn
    \/ Next_2
    \/ Tell
    \/ \E self \in Office: Pass(self)
    \/ \E self \in Office: On_Data(self)
    \/ \E self \in Office: On_k(self)

Spec == Init /\ [][Next]_vars

\* for some copy
for_some_copy == (\E c \in Office: Can_Office_Pass(c)) = (free("paris") \/ free("rome"))

\* for a chosen copy
for_a_chosen_copy == Can_Office_Pass(chosen) => got[chosen] > 0

\* with a value
with_a_value == \A k \in 0..2: told(k) = (line = <<[type |-> "Data", n |-> k]>>)

\* to anyone
to_anyone == ((\E c \in Office: Sends_Office_Pass(c, LAMBDA e: e.kind = "send" /\ e.actor = "Office" /\ e.channel \in {"tray"} /\ e.msg = 0)) \/ (\E c_1 \in Office: Sends_Office_On(c_1, LAMBDA e: e.kind = "send" /\ e.actor = "Office" /\ e.channel \in {"tray"} /\ e.msg = 0))) = (BagCardinality(tray["paris"]) + BagCardinality(tray["rome"]) = 1)

\* from a tray
from_a_tray == (Receives_Office_On("paris", LAMBDA e: e.kind = "receive" /\ e.actor = "Office" /\ e.id = "paris" /\ e.channel \in {"tray"} /\ e.msg = n) \/ Receives_Office_On_2("paris", LAMBDA e: e.kind = "receive" /\ e.actor = "Office" /\ e.id = "paris" /\ e.channel \in {"tray"} /\ e.msg = n)) = (n \in BagToSet(tray["paris"]) /\ 0 \notin BagToSet(tray["rome"]) /\ BagCardinality(tray["rome"]) = 0)

\* before, in a definition
before_in_a_definition == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Pass" /\ e.actor = "Office" /\ e.id = "rome") => Was_Can_Office_Pass("rome")
=================================================================

---- possible_messages.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT for_some_copy
INVARIANT for_a_chosen_copy
INVARIANT with_a_value
INVARIANT to_anyone
INVARIANT from_a_tray
INVARIANT before_in_a_definition
