-------------------- MODULE alternating_bit --------------------
\* Alternating bit
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES bit, item, expected, delivered, to_receiver, to_sender, matched
vars == <<bit, item, expected, delivered, to_receiver, to_sender, matched>>

TypeOK ==
    /\ bit \in 0..1
    /\ item \in 0..2
    /\ expected \in 0..1
    /\ Len(delivered) <= 3 /\ delivered \in Seq(0..2)
    /\ Len(to_receiver) <= 1 /\ to_receiver \in Seq([type: {"Data"}, bit: 0..1, item: 0..2] \cup [type: {"Ack"}, bit: 0..1])
    /\ Len(to_sender) <= 1 /\ to_sender \in Seq([type: {"Data"}, bit: 0..1, item: 0..2] \cup [type: {"Ack"}, bit: 0..1])

Init ==
    /\ bit = 0
    /\ item = 0
    /\ expected = 0
    /\ delivered = <<>>
    /\ to_receiver = <<>>
    /\ to_sender = <<>>
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Transmit" /\ e.actor = "Sender" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Transmit" /\ e.actor = "Sender" /\ e.id = 1) THEN {2} ELSE {}) \cup (IF 2 \in matched /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "Receiver" /\ e.id = 1 /\ e.msg.type = "Data") THEN {3} ELSE {}) \cup (matched \cap {1}) \cup (matched \cap {2})

Transmit ==
    /\ Len(to_receiver) < 1
    /\ to_receiver' = Append(to_receiver, [type |-> "Data", bit |-> bit, item |-> item])
    /\ UNCHANGED <<bit, item, expected, delivered, to_sender>>
    /\ Record(<<[kind |-> "step", actor |-> "Sender", id |-> 1, name |-> "Transmit"], [kind |-> "send", actor |-> "Sender", id |-> 1, channel |-> "to_receiver", msg |-> [type |-> "Data", bit |-> bit, item |-> item]]>>, FALSE)

On_Ack ==
    /\ to_sender # <<>>
    /\ LET msg == Head(to_sender)
       IN  /\ msg.type = "Ack"
           /\ bit' = (IF msg.bit = bit THEN 1 - bit ELSE bit)
           /\ item' = (IF msg.bit = bit THEN (item + 1) % 3 ELSE item)
           /\ to_sender' = Tail(to_sender)
           /\ UNCHANGED <<expected, delivered, to_receiver>>
           /\ Record(<<[kind |-> "receive", actor |-> "Sender", id |-> 1, channel |-> "to_sender", msg |-> msg]>>, FALSE)

On_Data ==
    /\ to_receiver # <<>>
    /\ LET msg == Head(to_receiver)
       IN  /\ msg.type = "Data"
           /\ ((msg.bit = expected /\ Len(delivered) < 3) => Assert(Len(Append(delivered, msg.item)) <= 3 /\ Append(delivered, msg.item) \in Seq(0..2), "delivered would leave its type"))
           /\ Len(to_sender) < 1
           /\ expected' = (IF msg.bit = expected THEN 1 - expected ELSE expected)
           /\ delivered' = (IF msg.bit = expected THEN IF Len(delivered) < 3 THEN Append(delivered, msg.item) ELSE delivered ELSE delivered)
           /\ to_receiver' = Tail(to_receiver)
           /\ to_sender' = Append(to_sender, [type |-> "Ack", bit |-> msg.bit])
           /\ UNCHANGED <<bit, item>>
           /\ Record(<<[kind |-> "receive", actor |-> "Receiver", id |-> 1, channel |-> "to_receiver", msg |-> msg], [kind |-> "send", actor |-> "Receiver", id |-> 1, channel |-> "to_sender", msg |-> [type |-> "Ack", bit |-> msg.bit]]>>, FALSE)

Lose ==
    /\ \E i \in DOMAIN to_receiver:
         /\ (i > 1 => to_receiver[i - 1] # to_receiver[i])
         /\ to_receiver' = SubSeq(to_receiver, 1, i - 1) \o SubSeq(to_receiver, i + 1, Len(to_receiver))
         /\ UNCHANGED <<bit, item, expected, delivered, to_sender>>
         /\ Record(<<>>, FALSE)

to_sender_Lose ==
    /\ \E i \in DOMAIN to_sender:
         /\ (i > 1 => to_sender[i - 1] # to_sender[i])
         /\ to_sender' = SubSeq(to_sender, 1, i - 1) \o SubSeq(to_sender, i + 1, Len(to_sender))
         /\ UNCHANGED <<bit, item, expected, delivered, to_receiver>>
         /\ Record(<<>>, FALSE)

Next ==
    \/ Transmit
    \/ On_Ack
    \/ On_Data
    \/ Lose
    \/ to_sender_Lose

\* A run may stop where none of these is possible.
FairStep ==
    \/ Transmit
    \/ On_Ack
    \/ On_Data

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Transmit /\ ~ENABLED (Transmit /\ UNCHANGED vars))
    /\ SF_vars(On_Ack)
    /\ SF_vars(On_Data)

Spec == Init /\ [][Next]_vars /\ Fairness

\* delivered in order
delivered_in_order == \A i \in Elems([i \in 1..Len(delivered) |-> i - 1]): delivered[i + 1] = i

\* progress
progress_2 == <>(Len(delivered) = 3 /\ vars = vars)

\* scenario: a lost message is resent
\* Possible if TLC finds this violated.
scenario_a_lost_message_is_resent == TypeOK => 3 \notin matched
===============================================================

---- alternating_bit.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT delivered_in_order
PROPERTY progress_2

---- alternating_bit_scenario_a_lost_message_is_resent.cfg: scenario: a lost message is resent
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_a_lost_message_is_resent
