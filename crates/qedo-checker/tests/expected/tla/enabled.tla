-------------------- MODULE enabled --------------------
\* Enabled
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Client == 1..2

VARIABLES lock, got, tries, pc, wire, seen, last
vars == <<lock, got, tries, pc, wire, seen, last>>

TypeOK ==
    /\ lock \in 0..2
    /\ got \in 0..2
    /\ tries \in [Client -> 0..2]
    /\ Len(wire) <= 1 /\ wire \in Seq(0..2)
    /\ seen \in 0..1

Init ==
    /\ lock = 0
    /\ got = 0
    /\ tries = [self \in Client |-> 0]
    /\ pc = [self \in Client |-> "start"]
    /\ wire = <<>>
    /\ seen = 0
    /\ last = [events |-> <<>>, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]

Reset ==
    /\ lock = 0 /\ got = 2
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Reset"]
       IN  /\ IF event.kind = "step" /\ event.name = "Poll" /\ event.actor = "Server" /\ event.id = 1
              THEN /\ IF lock = 2
                      THEN /\ got' = 0
                           /\ seen' = 1
                           /\ UNCHANGED <<lock, tries, pc, wire>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ got' = 0
                           /\ UNCHANGED <<lock, tries, pc, wire, seen>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ got' = 0
                   /\ UNCHANGED <<lock, tries, pc, wire, seen>>
                   /\ Record(<<event>>, FALSE)

Client_start(self) ==
    /\ pc[self] = "start"
    /\ lock = 0
    /\ LET event == [kind |-> "step", actor |-> "Client", id |-> self, name |-> "start"]
       IN  /\ IF event.kind = "step" /\ event.name = "Poll" /\ event.actor = "Server" /\ event.id = 1
              THEN /\ IF self = 2
                      THEN /\ lock' = self
                           /\ pc' = [pc EXCEPT ![self] = "inside"]
                           /\ seen' = 1
                           /\ UNCHANGED <<got, tries, wire>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ lock' = self
                           /\ pc' = [pc EXCEPT ![self] = "inside"]
                           /\ UNCHANGED <<got, tries, wire, seen>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ lock' = self
                   /\ pc' = [pc EXCEPT ![self] = "inside"]
                   /\ UNCHANGED <<got, tries, wire, seen>>
                   /\ Record(<<event>>, FALSE)

Client_inside(self) ==
    /\ pc[self] = "inside"
    /\ LET event == [kind |-> "step", actor |-> "Client", id |-> self, name |-> "inside"]
       IN  /\ IF event.kind = "step" /\ event.name = "Poll" /\ event.actor = "Server" /\ event.id = 1
              THEN /\ IF 0 = 2
                      THEN /\ lock' = 0
                           /\ pc' = [pc EXCEPT ![self] = "Done"]
                           /\ seen' = 1
                           /\ UNCHANGED <<got, tries, wire>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ lock' = 0
                           /\ pc' = [pc EXCEPT ![self] = "Done"]
                           /\ UNCHANGED <<got, tries, wire, seen>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ lock' = 0
                   /\ pc' = [pc EXCEPT ![self] = "Done"]
                   /\ UNCHANGED <<got, tries, wire, seen>>
                   /\ Record(<<event>>, FALSE)

Client_process(self) ==
    \/ Client_start(self)
    \/ Client_inside(self)

Try(self) ==
    /\ tries[self] < got
    /\ LET event == [kind |-> "step", actor |-> "Client", id |-> self, name |-> "Try"]
       IN  /\ IF event.kind = "step" /\ event.name = "Poll" /\ event.actor = "Server" /\ event.id = 1
              THEN /\ IF lock = 2
                      THEN /\ tries' = [tries EXCEPT ![self] = tries[self] + 1]
                           /\ seen' = 1
                           /\ UNCHANGED <<lock, got, pc, wire>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ tries' = [tries EXCEPT ![self] = tries[self] + 1]
                           /\ UNCHANGED <<lock, got, pc, wire, seen>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ tries' = [tries EXCEPT ![self] = tries[self] + 1]
                   /\ UNCHANGED <<lock, got, pc, wire, seen>>
                   /\ Record(<<event>>, FALSE)

Poll ==
    /\ lock # 0
    /\ Len(wire) < 1
    /\ LET event == [kind |-> "step", actor |-> "Server", id |-> 1, name |-> "Poll"]
       IN  /\ IF event.kind = "step" /\ event.name = "Poll" /\ event.actor = "Server" /\ event.id = 1
              THEN /\ IF lock = 2
                      THEN /\ wire' = Append(wire, 2)
                           /\ seen' = 1
                           /\ UNCHANGED <<lock, got, tries, pc>>
                           /\ Record(<<event, [kind |-> "send", actor |-> "Server", id |-> 1, channel |-> "wire", msg |-> 2]>>, FALSE)
                      ELSE /\ wire' = Append(wire, 2)
                           /\ UNCHANGED <<lock, got, tries, pc, seen>>
                           /\ Record(<<event, [kind |-> "send", actor |-> "Server", id |-> 1, channel |-> "wire", msg |-> 2]>>, FALSE)
              ELSE /\ wire' = Append(wire, 2)
                   /\ UNCHANGED <<lock, got, tries, pc, seen>>
                   /\ Record(<<event, [kind |-> "send", actor |-> "Server", id |-> 1, channel |-> "wire", msg |-> 2]>>, FALSE)

On_x ==
    /\ wire # <<>>
    /\ LET msg == Head(wire)
       IN  /\ got' = msg
           /\ wire' = Tail(wire)
           /\ UNCHANGED <<lock, tries, pc, seen>>
           /\ Record(<<[kind |-> "receive", actor |-> "Server", id |-> 1, channel |-> "wire", msg |-> msg]>>, FALSE)

Next ==
    \/ Reset
    \/ \E self \in Client: Client_process(self)
    \/ \E self \in Client: Try(self)
    \/ Poll
    \/ On_x

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ UNCHANGED <<lock, got, tries, pc, wire, seen>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Reset /\ ~ENABLED (Reset /\ UNCHANGED vars))
    /\ \A self \in Client: WF_vars(Client_process(self))
    /\ \A self \in Client: WF_vars(Try(self))
    /\ WF_vars(Poll /\ ~ENABLED (Poll /\ UNCHANGED vars))
    /\ WF_vars(On_x)
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Finish]_vars /\ Fairness

\* Left out: "an action of the model": `enabled` is not supported yet.

\* Left out: "some copy": `enabled` is not supported yet.

\* Left out: "one copy": `enabled` is not supported yet.

\* Left out: "a copy in a definition": `enabled` is not supported yet.

\* Left out: "a step of a process": `enabled` is not supported yet.

\* Left out: "an action of a copy": `enabled` is not supported yet.

\* Left out: "a message sent": `enabled` is not supported yet.

\* Left out: "never sent": `enabled` is not supported yet.

\* Left out: "a message received": `enabled` is not supported yet.

\* Left out: "before the step": `enabled` is not supported yet.

\* Left out: "monitors do not block": `enabled` is not supported yet.

\* Left out: "a message with a value": `enabled` is not supported yet.

\* Left out: "a message with a variable": `enabled` is not supported yet.

\* Left out: "a value without parameters": `enabled` is not supported yet.

\* Left out: "in time": `enabled` is not supported yet.

\* Left out: "fails": `enabled` is not supported yet.

\* Left out: "reached": `enabled` is not supported yet.
=======================================================

---- enabled.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- left out: an action of the model: `enabled` is not supported yet

---- left out: some copy: `enabled` is not supported yet

---- left out: one copy: `enabled` is not supported yet

---- left out: a copy in a definition: `enabled` is not supported yet

---- left out: a step of a process: `enabled` is not supported yet

---- left out: an action of a copy: `enabled` is not supported yet

---- left out: a message sent: `enabled` is not supported yet

---- left out: never sent: `enabled` is not supported yet

---- left out: a message received: `enabled` is not supported yet

---- left out: before the step: `enabled` is not supported yet

---- left out: monitors do not block: `enabled` is not supported yet

---- left out: a message with a value: `enabled` is not supported yet

---- left out: a message with a variable: `enabled` is not supported yet

---- left out: a value without parameters: `enabled` is not supported yet

---- left out: in time: `enabled` is not supported yet

---- left out: fails: `enabled` is not supported yet

---- left out: reached: `enabled` is not supported yet
