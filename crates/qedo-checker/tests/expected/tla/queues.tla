-------------------- MODULE queues --------------------
\* Queues
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Hand == 1..2

VARIABLES worked, stopped, signals, inbox, open
vars == <<worked, stopped, signals, inbox, open>>

TypeOK ==
    /\ worked \in 0..3
    /\ stopped \in BOOLEAN
    /\ Len(signals) <= 2 /\ signals \in Seq({"go", "halt", "odd"})
    /\ \A c \in Hand: BagCardinality(inbox[c]) <= 1 /\ \A m \in DOMAIN inbox[c]: m \in [type: {"Work"}, n: 0..1] \cup [type: {"Rest"}] \cup [type: {"Noise"}]
    /\ open \in 0..2

Init ==
    /\ worked = 0
    /\ stopped = FALSE
    /\ signals = <<>>
    /\ inbox = [self \in Hand |-> EmptyBag]
    /\ open = 0

Shout ==
    /\ \E s \in {"go", "halt", "odd"}:
         /\ Len(signals) < 2
         /\ signals' = Append(signals, s)
         /\ UNCHANGED <<worked, stopped, inbox, open>>

Call ==
    /\ \E who \in Hand:
         /\ \E m \in {[type |-> "Work", n |-> 1], [type |-> "Noise"]}:
              /\ inbox' = [inbox EXCEPT ![who] = IF BagCardinality(inbox[who]) < 1 THEN inbox[who] (+) SetToBag({m}) ELSE inbox[who]]
              /\ UNCHANGED <<worked, stopped, signals, open>>

All ==
    /\ LET new_inbox == [q \in Hand |-> IF BagCardinality(inbox[q]) < 1 THEN inbox[q] (+) SetToBag({[type |-> "Rest"]}) ELSE inbox[q]]
       IN  /\ inbox' = new_inbox
           /\ UNCHANGED <<worked, stopped, signals, open>>

On_go ==
    /\ signals # <<>>
    /\ LET msg == Head(signals)
       IN  /\ msg = "go"
           /\ LET new_inbox == [q \in Hand |-> IF BagCardinality(inbox[q]) < 1 THEN inbox[q] (+) SetToBag({[type |-> "Work", n |-> 0]}) ELSE inbox[q]]
              IN  /\ \E new_inbox_1 \in {[q \in Hand |-> IF BagCardinality(new_inbox[q]) < 1 THEN new_inbox[q] (+) SetToBag({[type |-> "Work", n |-> 1]}) ELSE new_inbox[q]]}:
                       /\ LET event == [kind |-> "receive", actor |-> "Boss", id |-> 1, channel |-> "signals", msg |-> msg]
                              test == event.kind = "receive" /\ event.actor = "Boss" /\ event.id = 1 /\ event.channel \in {"signals"} /\ event.msg = "go"
                              test_1 == event.kind = "receive" /\ event.actor = "Hand" /\ event.channel \in {"inbox"} /\ event.msg.type = "Work"
                          IN  /\ (test_1 => Assert((IF event.msg.n = 1 /\ event.id > 0 THEN 0 ELSE IF test THEN Min({open + 1, 2}) ELSE open) < 3, "few at once"))
                              /\ signals' = Tail(signals)
                              /\ inbox' = new_inbox_1
                              /\ open' = (IF test_1 THEN IF event.msg.n = 1 /\ event.id > 0 THEN 0 ELSE IF test THEN Min({open + 1, 2}) ELSE open ELSE IF test THEN Min({open + 1, 2}) ELSE open)
                              /\ UNCHANGED <<worked, stopped>>

On_halt ==
    /\ signals # <<>>
    /\ LET msg == Head(signals)
       IN  /\ msg = "halt"
           /\ LET event == [kind |-> "receive", actor |-> "Boss", id |-> 1, channel |-> "signals", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "Boss" /\ event.id = 1 /\ event.channel \in {"signals"} /\ event.msg = "go"
                  test_1 == event.kind = "receive" /\ event.actor = "Hand" /\ event.channel \in {"inbox"} /\ event.msg.type = "Work"
              IN  /\ (test_1 => Assert((IF event.msg.n = 1 /\ event.id > 0 THEN 0 ELSE IF test THEN Min({open + 1, 2}) ELSE open) < 3, "few at once"))
                  /\ stopped' = TRUE
                  /\ signals' = Tail(signals)
                  /\ open' = (IF test_1 THEN IF event.msg.n = 1 /\ event.id > 0 THEN 0 ELSE IF test THEN Min({open + 1, 2}) ELSE open ELSE IF test THEN Min({open + 1, 2}) ELSE open)
                  /\ UNCHANGED <<worked, inbox>>

Ignore ==
    /\ signals # <<>>
    /\ LET msg == Head(signals)
       IN  /\ msg = "odd"
           /\ signals' = Tail(signals)
           /\ UNCHANGED <<worked, stopped, inbox, open>>

On_Work(self) ==
    /\ \E msg \in BagToSet(inbox[self]):
         /\ msg.type = "Work"
         /\ LET event == [kind |-> "receive", actor |-> "Hand", id |-> self, channel |-> "inbox", msg |-> msg]
                test == event.kind = "receive" /\ event.actor = "Boss" /\ event.id = 1 /\ event.channel \in {"signals"} /\ event.msg = "go"
                test_1 == event.kind = "receive" /\ event.actor = "Hand" /\ event.channel \in {"inbox"} /\ event.msg.type = "Work"
            IN  /\ (test_1 => Assert((IF event.msg.n = 1 /\ event.id > 0 THEN 0 ELSE IF test THEN Min({open + 1, 2}) ELSE open) < 3, "few at once"))
                /\ worked' = Min({worked + msg.n, 3})
                /\ inbox' = [inbox EXCEPT ![self] = inbox[self] (-) SetToBag({msg})]
                /\ open' = (IF test_1 THEN IF event.msg.n = 1 /\ event.id > 0 THEN 0 ELSE IF test THEN Min({open + 1, 2}) ELSE open ELSE IF test THEN Min({open + 1, 2}) ELSE open)
                /\ UNCHANGED <<stopped, signals>>

Hand_Ignore(self) ==
    /\ \E msg \in BagToSet(inbox[self]):
         /\ (msg.type = "Noise" \/ msg.type = "Rest")
         /\ inbox' = [inbox EXCEPT ![self] = inbox[self] (-) SetToBag({msg})]
         /\ UNCHANGED <<worked, stopped, signals, open>>

Next ==
    \/ Shout
    \/ Call
    \/ All
    \/ On_go
    \/ On_halt
    \/ Ignore
    \/ \E self \in Hand: On_Work(self)
    \/ \E self \in Hand: Hand_Ignore(self)

Spec == Init /\ [][Next]_vars

\* all work
\* Possible if TLC finds this violated.
all_work == TypeOK => ~(worked = 3)
======================================================

---- queues.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- queues_all_work.cfg: all work
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT all_work
