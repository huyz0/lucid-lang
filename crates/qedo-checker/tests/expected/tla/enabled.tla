-------------------- MODULE enabled --------------------
\* Enabled
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Client == 1..2

VARIABLES lock, got, tries, pc, wire, seen, last, was_lock, was_got
vars == <<lock, got, tries, pc, wire, seen, last, was_lock, was_got>>

Can_Reset ==
    /\ lock = 0 /\ got = 2
Can_Client_start(self) ==
    /\ pc[self] = "start"
    /\ lock = 0
busy == ~(\E c \in Client: Can_Client_start(c))
can_start(c) == Can_Client_start(c)
Can_Client_inside(self) ==
    /\ pc[self] = "inside"
Can_Client_Try(self) ==
    /\ tries[self] < got
    /\ (tries[self] + 1) \in 0..2
Sends_Server_Poll(Fits(_)) ==
    /\ lock # 0
    /\ Len(wire) < 1
    /\ Fits([kind |-> "send", actor |-> "Server", id |-> 1, channel |-> "wire", msg |-> 2])
Can_Server_Poll ==
    /\ lock # 0
    /\ Len(wire) < 1
Receives_Server_On(Fits(_)) ==
    /\ wire # <<>>
    /\ LET msg_1 == Head(wire)
       IN  /\ Fits([kind |-> "receive", actor |-> "Server", id |-> 1, channel |-> "wire", msg |-> msg_1])
Was_Can_Reset ==
    /\ was_lock = 0 /\ was_got = 2
can_send(k) == Sends_Server_Poll(LAMBDA e: e.kind = "send" /\ e.actor = "Server" /\ e.id = 1 /\ e.msg = k)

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
    /\ was_lock = lock
    /\ was_got = got

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]
    /\ was_lock' = lock
    /\ was_got' = got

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
    /\ was_lock' = lock
    /\ was_got' = got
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

\* an action of the model
an_action_of_the_model == Can_Reset = (lock = 0 /\ got = 2)

\* some copy
some_copy == busy = (lock # 0 \/ (\A c \in Client: ~(pc[c] = "start")))

\* one copy
one_copy == Can_Client_start(1) = (lock = 0 /\ pc[1] = "start")

\* a copy in a definition
a_copy_in_a_definition == \A c \in Client: can_start(c) => pc[c] = "start"

\* a step of a process
a_step_of_a_process == Can_Client_inside(2) => lock = 2

\* an action of a copy
an_action_of_a_copy == (\E c \in Client: Can_Client_Try(c)) = (\E c \in Client: tries[c] < got)

\* a message sent
a_message_sent == Sends_Server_Poll(LAMBDA e: e.kind = "send" /\ e.actor = "Server" /\ e.id = 1 /\ e.msg = 2) = Can_Server_Poll

\* never sent
never_sent == ~Sends_Server_Poll(LAMBDA e: e.kind = "send" /\ e.actor = "Server" /\ e.id = 1 /\ e.msg = 1)

\* a message received
a_message_received == Receives_Server_On(LAMBDA e: e.kind = "receive" /\ e.actor = "Server" /\ e.id = 1) => ~Can_Server_Poll

\* before the step
before_the_step == last.ended \/ ((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Reset" /\ e.actor = none) => Was_Can_Reset)

\* monitors do not block
monitors_do_not_block == (lock = 1 /\ Sends_Server_Poll(LAMBDA e: e.kind = "send" /\ e.actor = "Server" /\ e.id = 1)) => Can_Server_Poll

\* a message with a value
a_message_with_a_value == \A k \in 0..2: can_send(k) => k = 2

\* a message with a variable
a_message_with_a_variable == Sends_Server_Poll(LAMBDA e: e.kind = "send" /\ e.actor = "Server" /\ e.id = 1 /\ e.msg = got) => got = 2

\* a value without parameters
\* Possible if TLC finds this violated.
a_value_without_parameters == TypeOK => ~can_send(2)

\* in time
in_time == (Can_Client_inside(1) = TRUE /\ vars = vars) ~> lock = 0

\* fails
fails == \E c \in Client: Can_Client_start(c)

\* reached
\* Possible if TLC finds this violated.
reached == TypeOK => ~(Can_Reset /\ (\E c \in Client: Can_Client_start(c)))
=======================================================

---- enabled.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT an_action_of_the_model
INVARIANT some_copy
INVARIANT one_copy
INVARIANT a_copy_in_a_definition
INVARIANT a_step_of_a_process
INVARIANT an_action_of_a_copy
INVARIANT a_message_sent
INVARIANT never_sent
INVARIANT a_message_received
INVARIANT before_the_step
INVARIANT monitors_do_not_block
INVARIANT a_message_with_a_value
INVARIANT a_message_with_a_variable
INVARIANT fails
PROPERTY in_time

---- enabled_a_value_without_parameters.cfg: a value without parameters
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_value_without_parameters

---- enabled_reached.cfg: reached
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT reached
