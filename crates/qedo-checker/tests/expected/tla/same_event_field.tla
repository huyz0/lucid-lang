-------------------- MODULE same_event_field --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Keyed == {"ann", "bob"}

VARIABLES id, msg, ns, ss, last, was_msg
vars == <<id, msg, ns, ss, last, was_msg>>

TypeOK ==
    /\ id \in 0..1
    /\ msg \in 0..1
    /\ Len(ns) <= 1 /\ ns \in Seq([type: {"One"}, n: 0..1])
    /\ Len(ss) <= 1 /\ ss \in Seq([type: {"Two"}, s: {"ann", "bob"}])

Init ==
    /\ id = 0
    /\ msg = 0
    /\ ns = <<>>
    /\ ss = <<>>
    /\ last = [events |-> <<>>, ended |-> FALSE]
    /\ was_msg = msg

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]
    /\ was_msg' = msg

Open(self) ==
    /\ id' = 1
    /\ UNCHANGED <<msg, ns, ss>>
    /\ Record(<<[kind |-> "step", actor |-> "Keyed", id |-> self, name |-> "Open"]>>, FALSE)

Close ==
    /\ id' = 0
    /\ UNCHANGED <<msg, ns, ss>>
    /\ Record(<<[kind |-> "step", actor |-> "Only", id |-> 1, name |-> "Close"]>>, FALSE)

Send ==
    /\ Len(ns) < 1
    /\ Len(ss) < 1
    /\ msg' = 1 - msg
    /\ ns' = Append(ns, [type |-> "One", n |-> 0])
    /\ ss' = Append(ss, [type |-> "Two", s |-> "ann"])
    /\ UNCHANGED id
    /\ Record(<<[kind |-> "step", actor |-> "Sender", id |-> 1, name |-> "Send"], [kind |-> "send", actor |-> "Sender", id |-> 1, channel |-> "ns", msg |-> [type |-> "One", n |-> 0]], [kind |-> "send", actor |-> "Sender", id |-> 1, channel |-> "ss", msg |-> [type |-> "Two", s |-> "ann"]]>>, FALSE)

On_One ==
    /\ ns # <<>>
    /\ LET msg_1 == Head(ns)
       IN  /\ msg_1.type = "One"
           /\ id' = 0
           /\ ns' = Tail(ns)
           /\ UNCHANGED <<msg, ss>>
           /\ Record(<<[kind |-> "receive", actor |-> "Taker", id |-> 1, channel |-> "ns", msg |-> msg_1]>>, FALSE)

On_Two ==
    /\ ss # <<>>
    /\ LET msg_1 == Head(ss)
       IN  /\ msg_1.type = "Two"
           /\ id' = 0
           /\ ss' = Tail(ss)
           /\ UNCHANGED <<msg, ns>>
           /\ Record(<<[kind |-> "receive", actor |-> "Taker", id |-> 1, channel |-> "ss", msg |-> msg_1]>>, FALSE)

Next ==
    \/ \E self \in Keyed: Open(self)
    \/ Close
    \/ Send
    \/ On_One
    \/ On_Two

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ was_msg' = msg
    /\ UNCHANGED <<id, msg, ns, ss>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in Keyed: WF_vars(Open(self) /\ ~ENABLED (Open(self) /\ UNCHANGED vars))
    /\ WF_vars(Close /\ ~ENABLED (Close /\ UNCHANGED vars))
    /\ WF_vars(Send /\ ~ENABLED (Send /\ UNCHANGED vars))
    /\ WF_vars(On_One)
    /\ WF_vars(On_Two)
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Finish]_vars /\ Fairness

\* opened
opened == last.ended \/ ((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Open" /\ e.actor = "Keyed" /\ e.id = "ann") => id = 1)

\* closed
closed == last.ended \/ ((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Close" /\ e.actor = "Only" /\ e.id = 1) => id = 0)

\* read
read == last.ended \/ ((\E e \in Elems(last.events): e.kind = "send" /\ e.actor = "Sender" /\ e.id = 1 /\ e.channel \in {"ns"} /\ e.msg.type = "One" /\ e.msg.n = 0) => msg # was_msg)

\* id
id_2 == <>(id = 1)
================================================================

---- same_event_field.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT opened
INVARIANT closed
INVARIANT read
PROPERTY id_2
