-------------------- MODULE monitors --------------------
\* Monitors
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Client == 1..2

VARIABLES waiting, net, back, open, replies
vars == <<waiting, net, back, open, replies>>

TypeOK ==
    /\ waiting \in [Client -> BOOLEAN]
    /\ Len(net) <= 2 /\ net \in Seq([type: {"Request"}, from: Client] \cup [type: {"Reply"}])
    /\ \A c \in Client: Len(back[c]) <= 1 /\ back[c] \in Seq([type: {"Request"}, from: Client] \cup [type: {"Reply"}])
    /\ open \in SUBSET Client
    /\ replies \in 0..1

Init ==
    /\ waiting = [self \in Client |-> FALSE]
    /\ net = <<>>
    /\ back = [self \in Client |-> <<>>]
    /\ open = {}
    /\ replies = 0

Ask(self) ==
    /\ ~waiting[self]
    /\ Len(net) < 2
    /\ waiting' = [waiting EXCEPT ![self] = TRUE]
    /\ net' = Append(net, [type |-> "Request", from |-> self])
    /\ UNCHANGED <<back, open, replies>>

On_Reply(self) ==
    /\ back[self] # <<>>
    /\ LET msg == Head(back[self])
       IN  /\ msg.type = "Reply"
           /\ LET event == [kind |-> "receive", actor |-> "Client", id |-> self, channel |-> "back", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "Server" /\ event.id = 1 /\ event.msg.type = "Request"
                  test_1 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Reply"
                  test_2 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Reply"
              IN  /\ (test_2 => Assert(\E e \in Elems(<<event>>): e.kind = "receive" /\ e.actor = "Client" /\ e.id = event.id /\ e.msg.type = "Reply", "the event is the last step")) = TRUE
                  /\ waiting' = [waiting EXCEPT ![self] = FALSE]
                  /\ back' = [back EXCEPT ![self] = Tail(back[self])]
                  /\ open' = (IF test_1 THEN (IF test THEN open \cup {event.msg.from} ELSE open) \ {event.id} ELSE IF test THEN open \cup {event.msg.from} ELSE open)
                  /\ replies' = (IF test_2 THEN 1 ELSE replies)
                  /\ UNCHANGED net

On_Request ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg.type = "Request"
           /\ Len(back[msg.from]) < 1
           /\ LET event == [kind |-> "receive", actor |-> "Server", id |-> 1, channel |-> "net", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "Server" /\ event.id = 1 /\ event.msg.type = "Request"
                  test_1 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Reply"
                  test_2 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Reply"
              IN  /\ (test_2 => Assert(\E e \in Elems(<<event, [kind |-> "send", actor |-> "Server", id |-> 1, channel |-> "back", msg |-> [type |-> "Reply"]]>>): e.kind = "receive" /\ e.actor = "Client" /\ e.id = event.id /\ e.msg.type = "Reply", "the event is the last step")) = TRUE
                  /\ net' = Tail(net)
                  /\ back' = [back EXCEPT ![msg.from] = Append(back[msg.from], [type |-> "Reply"])]
                  /\ open' = (IF test_1 THEN (IF test THEN open \cup {event.msg.from} ELSE open) \ {event.id} ELSE IF test THEN open \cup {event.msg.from} ELSE open)
                  /\ replies' = (IF test_2 THEN 1 ELSE replies)
                  /\ UNCHANGED waiting

Next ==
    \/ \E self \in Client: Ask(self)
    \/ \E self \in Client: On_Reply(self)
    \/ On_Request

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in Client: WF_vars(Ask(self) /\ ~ENABLED (Ask(self) /\ UNCHANGED vars))
    /\ \A self \in Client: WF_vars(On_Reply(self))
    /\ WF_vars(On_Request)

Spec == Init /\ [][Next]_vars /\ Fairness

\* every request is answered (not pending forever)
every_request_is_answered_not_pending_forever == [](<>(~(open # {})))

\* every request is answered: both clients are waiting
every_request_is_answered_both_clients_are_waiting == Cardinality(open) <= 1
========================================================

---- monitors.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT every_request_is_answered_both_clients_are_waiting
PROPERTY every_request_is_answered_not_pending_forever
