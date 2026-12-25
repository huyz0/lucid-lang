-------------------- MODULE mixed_c30 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Client == {"ana", "ben"}

VARIABLES got, pc, h, up, down, open, names, cnt, last, matched, matched_2
vars == <<got, pc, h, up, down, open, names, cnt, last, matched, matched_2>>

TypeOK ==
    /\ got \in [Client -> 0..2]
    /\ h \in [Client -> 0..2]
    /\ BagCardinality(up) <= 2 /\ \A m \in DOMAIN up: m \in [type: {"Req"}, from: Client, n: 0..1] \cup [type: {"Rep"}, n: 0..1] \cup [type: {"Noise"}]
    /\ \A c \in Client: Len(down[c]) <= 1 /\ down[c] \in Seq([type: {"Req"}, from: Client, n: 0..1] \cup [type: {"Rep"}, n: 0..1] \cup [type: {"Noise"}])
    /\ open \in SUBSET Client
    /\ names \in SUBSET {"ana", "ben"}
    /\ cnt \in 0..3

Init ==
    /\ got = [self \in Client |-> 0]
    /\ pc = [self \in Client |-> "start"]
    /\ h = [x \in Client |-> 0]
    /\ up = EmptyBag
    /\ down = [self \in Client |-> <<>>]
    /\ open = {}
    /\ names = {}
    /\ cnt = 0
    /\ last = [events |-> <<>>, ended |-> FALSE]
    /\ matched = {}
    /\ matched_2 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]
    /\ matched' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "Client" /\ e.id = "ana" /\ e.msg.type = "Req" THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "Client" /\ e.id = "ana" /\ e.msg.type = "Rep") THEN {2} ELSE {})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "Client" /\ e.id = "ben" /\ e.msg.type = "Req" THEN {1} ELSE {}) \cup (IF 1 \in matched_2 /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "Client" /\ e.id = "ben" /\ e.msg.type = "Rep") THEN {2} ELSE {})

Junk ==
    /\ BagCardinality(up) < 2
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Junk"]
           event_1 == [kind |-> "send", actor |-> none, id |-> none, channel |-> "up", msg |-> [type |-> "Noise"]]
           test == event.kind = "step" /\ event.name = "wait" /\ event.actor = "Client"
       IN  /\ (test => Assert(event.id \notin open, "still open"))
           /\ LET test_1 == event_1.kind = "send" /\ event_1.actor = "Client" /\ event_1.id = "ben" /\ event_1.msg.type = "Req" /\ event_1.msg.n = 1
                  test_2 == event.kind = "step" /\ event.name = "Junk" /\ event.actor = none
              IN  /\ up' = up (+) SetToBag({[type |-> "Noise"]})
                  /\ open' = (IF got["ana"] = 2 /\ got["ana"] = 1 THEN {} ELSE open)
                  /\ cnt' = (IF test_2 THEN 0 ELSE IF test_1 THEN Min({cnt + 1, 3}) ELSE cnt)
                  /\ UNCHANGED <<got, pc, h, down, names>>
                  /\ Record(<<event, event_1>>, FALSE)

Client_start(self) ==
    /\ pc[self] = "start"
    /\ got[self] < 2
    /\ \E k \in 0..1:
         /\ BagCardinality(up) < 2
         /\ LET event == [kind |-> "step", actor |-> "Client", id |-> self, name |-> "start"]
                event_1 == [kind |-> "send", actor |-> "Client", id |-> self, channel |-> "up", msg |-> [type |-> "Req", from |-> self, n |-> k]]
                test == event.kind = "step" /\ event.name = "wait" /\ event.actor = "Client"
            IN  /\ (test => Assert(event.id \notin open, "still open"))
                /\ LET test_1 == event_1.kind = "send" /\ event_1.actor = "Client" /\ event_1.id = "ben" /\ event_1.msg.type = "Req" /\ event_1.msg.n = 1
                       test_2 == event.kind = "step" /\ event.name = "Junk" /\ event.actor = none
                   IN  /\ pc' = [pc EXCEPT ![self] = "wait"]
                       /\ up' = up (+) SetToBag({[type |-> "Req", from |-> self, n |-> k]})
                       /\ open' = (IF got["ana"] = 2 /\ got["ana"] = 1 THEN {} ELSE open)
                       /\ cnt' = (IF test_2 THEN 0 ELSE IF test_1 THEN Min({cnt + 1, 3}) ELSE cnt)
                       /\ UNCHANGED <<got, h, down, names>>
                       /\ Record(<<event, event_1>>, FALSE)

Client_wait(self) ==
    /\ pc[self] = "wait"
    /\ down[self] # <<>>
    /\ LET msg == Head(down[self])
       IN  /\ msg.type = "Rep"
           /\ LET event == [kind |-> "step", actor |-> "Client", id |-> self, name |-> "wait"]
                  event_1 == [kind |-> "receive", actor |-> "Client", id |-> self, channel |-> "down", msg |-> msg]
                  test_3 == event_1.kind = "receive" /\ event_1.actor = "Server" /\ event_1.id = 1 /\ event_1.msg.type = "Req"
                  test_4 == event_1.kind = "receive" /\ event_1.actor = "Client" /\ event_1.msg.type = "Rep"
                  test_5 == event.kind = "step" /\ event.name = "wait" /\ event.actor = "Client"
              IN  /\ (test_5 => Assert(event.id \notin (IF test_4 THEN (IF test_3 THEN open \cup {event_1.msg.from} ELSE open) \ {event_1.id} ELSE IF test_3 THEN open \cup {event_1.msg.from} ELSE open), "still open"))
                  /\ LET test_6 == [got EXCEPT ![self] = Min({(got[self] + msg.n) + 1, 2})]["ana"] = 2 /\ got["ana"] = 1
                         test_7 == event.kind = "step" /\ event.name = "Junk" /\ event.actor = none
                     IN  /\ got' = [got EXCEPT ![self] = Min({(got[self] + msg.n) + 1, 2})]
                         /\ pc' = [pc EXCEPT ![self] = "start"]
                         /\ down' = [down EXCEPT ![self] = Tail(down[self])]
                         /\ open' = (IF test_6 THEN {} ELSE IF test_4 THEN (IF test_3 THEN open \cup {event_1.msg.from} ELSE open) \ {event_1.id} ELSE IF test_3 THEN open \cup {event_1.msg.from} ELSE open)
                         /\ names' = (IF test_4 THEN (IF test_3 THEN names \cup {event_1.msg.from} ELSE names) \ {event_1.id} ELSE IF test_3 THEN names \cup {event_1.msg.from} ELSE names)
                         /\ cnt' = (IF test_7 THEN 0 ELSE cnt)
                         /\ UNCHANGED <<h, up>>
                         /\ Record(<<event, event_1>>, FALSE)

Client_process(self) ==
    \/ Client_start(self)
    \/ Client_wait(self)

On_Req ==
    /\ \E msg \in BagToSet(up):
         /\ msg.type = "Req"
         /\ Len(down[msg.from]) < 1
         /\ LET event == [kind |-> "receive", actor |-> "Server", id |-> 1, channel |-> "up", msg |-> msg]
                event_1 == [kind |-> "send", actor |-> "Server", id |-> 1, channel |-> "down", msg |-> [type |-> "Rep", n |-> msg.n]]
                test == event.kind = "receive" /\ event.actor = "Server" /\ event.id = 1 /\ event.msg.type = "Req"
                test_1 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Rep"
                test_2 == event_1.kind = "send" /\ event_1.actor = "Client" /\ event_1.id = "ben" /\ event_1.msg.type = "Req" /\ event_1.msg.n = 1
            IN  /\ h' = [h EXCEPT ![msg.from] = Min({h[msg.from] + 1, 2})]
                /\ up' = up (-) SetToBag({msg})
                /\ down' = [down EXCEPT ![msg.from] = Append(down[msg.from], [type |-> "Rep", n |-> msg.n])]
                /\ open' = (IF got["ana"] = 2 /\ got["ana"] = 1 THEN {} ELSE IF test_1 THEN (IF test THEN open \cup {event.msg.from} ELSE open) \ {event.id} ELSE IF test THEN open \cup {event.msg.from} ELSE open)
                /\ names' = (IF test_1 THEN (IF test THEN names \cup {event.msg.from} ELSE names) \ {event.id} ELSE IF test THEN names \cup {event.msg.from} ELSE names)
                /\ cnt' = (IF test_2 THEN Min({cnt + 1, 3}) ELSE cnt)
                /\ UNCHANGED <<got, pc>>
                /\ Record(<<event, event_1>>, FALSE)

Ignore ==
    /\ \E msg \in BagToSet(up):
         /\ msg.type = "Noise"
         /\ up' = up (-) SetToBag({msg})
         /\ UNCHANGED <<got, pc, h, down, open, names, cnt>>
         /\ Record(<<>>, FALSE)

Next ==
    \/ Junk
    \/ \E self \in Client: Client_process(self)
    \/ On_Req
    \/ Ignore

\* A run may stop where none of these is possible.
FairStep ==
    \/ (\E self \in Client: Client_process(self))
    \/ On_Req
    \/ Ignore

\* A run that has stopped where more was possible is no deadlock.
Stopped == last.ended /\ ENABLED Next /\ UNCHANGED vars

\* The run may stop here, so this is no deadlock.
Ended == (\A x \in Client: got[x] = 2) \/ (\A c \in Client: pc[c] = "Done")
Terminating == Ended = TRUE /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED FairStep
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ UNCHANGED <<got, pc, h, up, down, open, names, cnt, matched, matched_2>>

Fairness ==
    /\ \A self \in Client: WF_vars(Client_process(self))
    /\ WF_vars(On_Req)
    /\ WF_vars(Ignore)
    /\ (WF_vars(Finish) \/ []<><<Next>>_vars \/ []<>(ENABLED (Junk /\ UNCHANGED vars)))

Spec == Init /\ [][(~last.ended /\ Next) \/ Stopped \/ Terminating \/ Finish]_vars /\ Fairness

\* answered: too many
answered_too_many == Cardinality(open) <= 1

\* answered (not pending forever)
answered_not_pending_forever == [](<>(~(open # {})))

\* second: cnt
second_cnt == cnt < 3

\* a
a ==
    /\ 2 \notin matched
    /\ 2 \notin matched_2

\* b
b ==
    /\ (got["ana"] = 2 => got["ben"] <= 2)
    /\ (got["ben"] = 2 => got["ana"] <= 2)

\* c
\* With c = Client[ana]: possible if TLC finds this violated.
c_2 == TypeOK => ~(got["ana"] = 2 /\ h["ana"] = 1)

\* c
\* With c = Client[ben]: possible if TLC finds this violated.
c_3 == TypeOK => ~(got["ben"] = 2 /\ h["ben"] = 1)

\* d
d ==
    /\ <>(got["ana"] = 2)
    /\ <>(got["ben"] = 2)

\* e
e_2 == last.ended \/ ((\E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "Server" /\ e.id = 1 /\ e.msg.type = "Req" /\ e.msg.n = 1) => Cardinality(DOMAIN h) = 2)

\* f
f == \A c \in Client: h[c] <= 2
=========================================================

---- mixed_c30.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT answered_too_many
INVARIANT second_cnt
INVARIANT a
INVARIANT b
INVARIANT e_2
INVARIANT f
PROPERTY answered_not_pending_forever
PROPERTY d

---- mixed_c30_c_2.cfg: c
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT c_2

---- mixed_c30_c_3.cfg: c
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT c_3
