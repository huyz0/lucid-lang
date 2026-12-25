-------------------- MODULE mixed_c02 --------------------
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
W == 1..2

VARIABLES x, s, c, d, h, k, t, last, was_x
vars == <<x, s, c, d, h, k, t, last, was_x>>

TypeOK ==
    /\ x \in 0..2
    /\ s \in [W -> 0..1]
    /\ Len(c) <= 2 /\ c \in Seq([type: {"A"}, n: 0..1] \cup [type: {"B"}])
    /\ \A c_1 \in W: Len(d[c_1]) <= 1 /\ d[c_1] \in Seq([type: {"A"}, n: 0..1] \cup [type: {"B"}])
    /\ Len(h) <= 2 /\ h \in Seq(0..1)
    /\ k \in 0..3
    /\ t \in 0..2

Init ==
    /\ x = 0
    /\ s = [self \in W |-> 0]
    /\ c = <<>>
    /\ d = [self \in W |-> <<>>]
    /\ h = <<>>
    /\ k = 0
    /\ t = 0
    /\ last = [ended |-> FALSE]
    /\ was_x = x

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [ended |-> FALSE]
    /\ was_x' = x

Two(self) ==
    /\ s[self] = 0
    /\ Len(c) < 2
    /\ Len(Append(c, [type |-> "A", n |-> 1])) < 2
    /\ LET event == [kind |-> "step", actor |-> "W", id |-> self, name |-> "Two"]
           event_1 == [kind |-> "send", actor |-> "W", id |-> self, channel |-> "c", msg |-> [type |-> "A", n |-> 1]]
           event_2 == [kind |-> "send", actor |-> "W", id |-> self, channel |-> "c", msg |-> [type |-> "A", n |-> 0]]
           event_3 == [kind |-> "send", actor |-> "W", id |-> self, channel |-> "d", msg |-> [type |-> "B"]]
           test == event_1.kind = "send" /\ event_1.actor = "W" /\ event_1.msg.type = "A"
           test_1 == event_2.kind = "send" /\ event_2.actor = "W" /\ event_2.msg.type = "A"
           new_h == Append(IF Len(IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h) < 2 THEN IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h ELSE Tail(IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h), event_2.msg.n)
           new_k == Min({(IF test THEN Min({k + event_1.id, 3}) ELSE k) + event_2.id, 3})
       IN  /\ (test => Assert(Len(Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n)) <= 2 /\ Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) \in Seq(0..1), "h would leave its type"))
           /\ LET test_2 == event_3.kind = "send" /\ event_3.actor = "W" /\ event_3.msg.type = "A"
              IN  /\ \E new_h_1 \in {IF test_2 THEN Append(IF Len(IF test_1 THEN new_h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h) < 2 THEN IF test_1 THEN new_h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h ELSE Tail(IF test_1 THEN new_h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h), event_3.msg.n) ELSE none}:
                       /\ \E new_k_1 \in {IF test_2 THEN Min({(IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k) + event_3.id, 3}) ELSE none}:
                            /\ (test_1 => Assert(Len(new_h) <= 2 /\ new_h \in Seq(0..1), "h would leave its type"))
                            /\ LET test_3 == event_1.kind = "send" /\ event_1.actor = "W" /\ event_1.msg.type = "B"
                               IN  /\ \E new_k_2 \in {IF test_3 THEN IF event_1.id = 1 THEN 0 ELSE IF test_2 THEN new_k_1 ELSE IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k ELSE none}:
                                        /\ LET test_4 == event_2.kind = "send" /\ event_2.actor = "W" /\ event_2.msg.type = "B"
                                           IN  /\ \E new_k_3 \in {IF test_4 THEN IF event_2.id = 1 THEN 0 ELSE IF test_3 THEN new_k_2 ELSE IF test_2 THEN new_k_1 ELSE IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k ELSE none}:
                                                    /\ LET test_5 == event_3.kind = "send" /\ event_3.actor = "W" /\ event_3.msg.type = "B"
                                                       IN  /\ \E new_k_4 \in {IF test_5 THEN IF event_3.id = 1 THEN 0 ELSE IF test_4 THEN new_k_3 ELSE IF test_3 THEN new_k_2 ELSE IF test_2 THEN new_k_1 ELSE IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k ELSE none}:
                                                                /\ \E new_k_5 \in {IF x # x THEN Max({(IF test_5 THEN new_k_4 ELSE IF test_4 THEN new_k_3 ELSE IF test_3 THEN new_k_2 ELSE IF test_2 THEN new_k_1 ELSE IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k) - 1, 0}) ELSE none}:
                                                                     /\ LET new_h_2 == IF x # x THEN IF new_k_5 = 2 THEN <<>> ELSE IF test_2 THEN new_h_1 ELSE IF test_1 THEN new_h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h ELSE IF test_2 THEN new_h_1 ELSE IF test_1 THEN new_h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h
                                                                            new_h_3 == IF x # x THEN IF new_k_5 = 2 THEN <<>> ELSE IF test_2 THEN new_h_1 ELSE IF test_1 THEN new_h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h ELSE IF test_2 THEN new_h_1 ELSE IF test_1 THEN new_h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h
                                                                        IN  /\ (test_2 => Assert(Len(new_h_1) <= 2 /\ new_h_1 \in Seq(0..1), "h would leave its type"))
                                                                            /\ LET test_6 == event.kind = "step" /\ event.name = "Two" /\ event.actor = "W" /\ event.id = 1
                                                                                   test_7 == event.kind = "step" /\ event.name = "Two" /\ event.actor = "W"
                                                                               IN  /\ s' = [s EXCEPT ![self] = 1]
                                                                                   /\ c' = Append(Append(c, [type |-> "A", n |-> 1]), [type |-> "A", n |-> 0])
                                                                                   /\ d' = [q \in W |-> IF Len(d[q]) < 1 THEN Append(d[q], [type |-> "B"]) ELSE d[q]]
                                                                                   /\ h' = new_h_3
                                                                                   /\ k' = (IF x # x THEN new_k_5 ELSE IF test_5 THEN new_k_4 ELSE IF test_4 THEN new_k_3 ELSE IF test_3 THEN new_k_2 ELSE IF test_2 THEN new_k_1 ELSE IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k)
                                                                                   /\ t' = (IF test_7 THEN IF 2 = event.id THEN 2 ELSE IF 1 = event.id THEN 1 ELSE IF test_6 THEN 1 ELSE t ELSE IF test_6 THEN 1 ELSE t)
                                                                                   /\ UNCHANGED x
                                                                                   /\ Record(<<event, event_1, event_2, event_3>>, FALSE)

On_B(self) ==
    /\ d[self] # <<>>
    /\ LET msg == Head(d[self])
       IN  /\ msg.type = "B"
           /\ LET event == [kind |-> "receive", actor |-> "W", id |-> self, channel |-> "d", msg |-> msg]
              IN  /\ IF event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "A"
                     THEN /\ IF event.id = 2
                             THEN /\ IF h # <<>>
                                     THEN /\ LET test_7 == Max({k - 1, 0}) = 2
                                                 test_8 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                             IN  /\ (test_8 => Assert(t # 2, "after two"))
                                                 /\ x' = (x + 1) % 3
                                                 /\ s' = [s EXCEPT ![self] = 0]
                                                 /\ d' = [d EXCEPT ![self] = Tail(d[self])]
                                                 /\ h' = (IF (x + 1) % 3 # x THEN IF test_7 THEN <<>> ELSE Tail(h) ELSE Tail(h))
                                                 /\ k' = (IF (x + 1) % 3 # x THEN Max({k - 1, 0}) ELSE k)
                                                 /\ t' = (IF test_8 THEN 0 ELSE t)
                                                 /\ UNCHANGED c
                                                 /\ Record(<<event>>, FALSE)
                                     ELSE /\ LET test_5 == Max({k - 1, 0}) = 2
                                                 test_6 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                             IN  /\ (test_6 => Assert(t # 2, "after two"))
                                                 /\ x' = (x + 1) % 3
                                                 /\ s' = [s EXCEPT ![self] = 0]
                                                 /\ d' = [d EXCEPT ![self] = Tail(d[self])]
                                                 /\ h' = (IF (x + 1) % 3 # x THEN IF test_5 THEN <<>> ELSE h ELSE h)
                                                 /\ k' = (IF (x + 1) % 3 # x THEN Max({k - 1, 0}) ELSE k)
                                                 /\ t' = (IF test_6 THEN 0 ELSE t)
                                                 /\ UNCHANGED c
                                                 /\ Record(<<event>>, FALSE)
                             ELSE /\ LET test_3 == Max({k - 1, 0}) = 2
                                         test_4 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                     IN  /\ (test_4 => Assert(t # 2, "after two"))
                                         /\ x' = (x + 1) % 3
                                         /\ s' = [s EXCEPT ![self] = 0]
                                         /\ d' = [d EXCEPT ![self] = Tail(d[self])]
                                         /\ h' = (IF (x + 1) % 3 # x THEN IF test_3 THEN <<>> ELSE h ELSE h)
                                         /\ k' = (IF (x + 1) % 3 # x THEN Max({k - 1, 0}) ELSE k)
                                         /\ t' = (IF test_4 THEN 0 ELSE t)
                                         /\ UNCHANGED c
                                         /\ Record(<<event>>, FALSE)
                     ELSE /\ LET test_1 == Max({k - 1, 0}) = 2
                                 test_2 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                             IN  /\ (test_2 => Assert(t # 2, "after two"))
                                 /\ x' = (x + 1) % 3
                                 /\ s' = [s EXCEPT ![self] = 0]
                                 /\ d' = [d EXCEPT ![self] = Tail(d[self])]
                                 /\ h' = (IF (x + 1) % 3 # x THEN IF test_1 THEN <<>> ELSE h ELSE h)
                                 /\ k' = (IF (x + 1) % 3 # x THEN Max({k - 1, 0}) ELSE k)
                                 /\ t' = (IF test_2 THEN 0 ELSE t)
                                 /\ UNCHANGED c
                                 /\ Record(<<event>>, FALSE)

On_A(self) ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "A"
           /\ (msg.n = s[self] \/ s[self] = 1) = TRUE
           /\ IF msg.n = 1
              THEN /\ LET event == [kind |-> "receive", actor |-> "W", id |-> self, channel |-> "c", msg |-> msg]
                          event_1 == [kind |-> "send", actor |-> "W", id |-> self, channel |-> "d", msg |-> [type |-> "B"]]
                          test == event_1.kind = "send" /\ event_1.actor = "W" /\ event_1.msg.type = "A"
                          test_1 == event_1.kind = "send" /\ event_1.actor = "W" /\ event_1.msg.type = "B"
                          new_k == IF event_1.id = 1 THEN 0 ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k
                      IN  /\ IF event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "A"
                             THEN /\ IF event.id = 2
                                     THEN /\ IF (IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h) # <<>>
                                             THEN /\ (test => Assert(Len(Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n)) <= 2 /\ Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) \in Seq(0..1), "h would leave its type"))
                                                  /\ \E new_k_4 \in {IF x # x THEN Max({(IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k) - 1, 0}) ELSE none}:
                                                       /\ LET test_6 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                                          IN  /\ (test_6 => Assert(t # 2, "after two"))
                                                              /\ c' = Tail(c)
                                                              /\ d' = [d EXCEPT ![3 - self] = IF Len(d[3 - self]) < 1 THEN Append(d[3 - self], [type |-> "B"]) ELSE d[3 - self]]
                                                              /\ h' = (IF x # x THEN IF new_k_4 = 2 THEN <<>> ELSE Tail(IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h) ELSE Tail(IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h))
                                                              /\ k' = (IF x # x THEN new_k_4 ELSE IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k)
                                                              /\ t' = (IF test_6 THEN 0 ELSE t)
                                                              /\ UNCHANGED <<x, s>>
                                                              /\ Record(<<event, event_1>>, FALSE)
                                             ELSE /\ \E new_k_3 \in {IF x # x THEN Max({(IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k) - 1, 0}) ELSE none}:
                                                       /\ (test => Assert(Len(Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n)) <= 2 /\ Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) \in Seq(0..1), "h would leave its type"))
                                                       /\ LET test_5 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                                          IN  /\ (test_5 => Assert(t # 2, "after two"))
                                                              /\ c' = Tail(c)
                                                              /\ d' = [d EXCEPT ![3 - self] = IF Len(d[3 - self]) < 1 THEN Append(d[3 - self], [type |-> "B"]) ELSE d[3 - self]]
                                                              /\ h' = (IF x # x THEN IF new_k_3 = 2 THEN <<>> ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h)
                                                              /\ k' = (IF x # x THEN new_k_3 ELSE IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k)
                                                              /\ t' = (IF test_5 THEN 0 ELSE t)
                                                              /\ UNCHANGED <<x, s>>
                                                              /\ Record(<<event, event_1>>, FALSE)
                                     ELSE /\ \E new_k_2 \in {IF x # x THEN Max({(IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k) - 1, 0}) ELSE none}:
                                               /\ (test => Assert(Len(Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n)) <= 2 /\ Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) \in Seq(0..1), "h would leave its type"))
                                               /\ LET test_4 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                                  IN  /\ (test_4 => Assert(t # 2, "after two"))
                                                      /\ c' = Tail(c)
                                                      /\ d' = [d EXCEPT ![3 - self] = IF Len(d[3 - self]) < 1 THEN Append(d[3 - self], [type |-> "B"]) ELSE d[3 - self]]
                                                      /\ h' = (IF x # x THEN IF new_k_2 = 2 THEN <<>> ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h)
                                                      /\ k' = (IF x # x THEN new_k_2 ELSE IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k)
                                                      /\ t' = (IF test_4 THEN 0 ELSE t)
                                                      /\ UNCHANGED <<x, s>>
                                                      /\ Record(<<event, event_1>>, FALSE)
                             ELSE /\ \E new_k_1 \in {IF x # x THEN Max({(IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k) - 1, 0}) ELSE none}:
                                       /\ (test => Assert(Len(Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n)) <= 2 /\ Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) \in Seq(0..1), "h would leave its type"))
                                       /\ LET test_3 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                          IN  /\ (test_3 => Assert(t # 2, "after two"))
                                              /\ c' = Tail(c)
                                              /\ d' = [d EXCEPT ![3 - self] = IF Len(d[3 - self]) < 1 THEN Append(d[3 - self], [type |-> "B"]) ELSE d[3 - self]]
                                              /\ h' = (IF x # x THEN IF new_k_1 = 2 THEN <<>> ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h ELSE IF test THEN Append(IF Len(h) < 2 THEN h ELSE Tail(h), event_1.msg.n) ELSE h)
                                              /\ k' = (IF x # x THEN new_k_1 ELSE IF test_1 THEN new_k ELSE IF test THEN Min({k + event_1.id, 3}) ELSE k)
                                              /\ t' = (IF test_3 THEN 0 ELSE t)
                                              /\ UNCHANGED <<x, s>>
                                              /\ Record(<<event, event_1>>, FALSE)
              ELSE /\ LET event == [kind |-> "receive", actor |-> "W", id |-> self, channel |-> "c", msg |-> msg]
                      IN  /\ IF event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "A"
                             THEN /\ IF event.id = 2
                                     THEN /\ IF h # <<>>
                                             THEN /\ LET test_14 == Max({k - 1, 0}) = 2
                                                         test_15 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                                     IN  /\ (test_15 => Assert(t # 2, "after two"))
                                                         /\ c' = Tail(c)
                                                         /\ h' = (IF x # x THEN IF test_14 THEN <<>> ELSE Tail(h) ELSE Tail(h))
                                                         /\ k' = (IF x # x THEN Max({k - 1, 0}) ELSE k)
                                                         /\ t' = (IF test_15 THEN 0 ELSE t)
                                                         /\ UNCHANGED <<x, s, d>>
                                                         /\ Record(<<event>>, FALSE)
                                             ELSE /\ LET test_12 == Max({k - 1, 0}) = 2
                                                         test_13 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                                     IN  /\ (test_13 => Assert(t # 2, "after two"))
                                                         /\ c' = Tail(c)
                                                         /\ h' = (IF x # x THEN IF test_12 THEN <<>> ELSE h ELSE h)
                                                         /\ k' = (IF x # x THEN Max({k - 1, 0}) ELSE k)
                                                         /\ t' = (IF test_13 THEN 0 ELSE t)
                                                         /\ UNCHANGED <<x, s, d>>
                                                         /\ Record(<<event>>, FALSE)
                                     ELSE /\ LET test_10 == Max({k - 1, 0}) = 2
                                                 test_11 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                             IN  /\ (test_11 => Assert(t # 2, "after two"))
                                                 /\ c' = Tail(c)
                                                 /\ h' = (IF x # x THEN IF test_10 THEN <<>> ELSE h ELSE h)
                                                 /\ k' = (IF x # x THEN Max({k - 1, 0}) ELSE k)
                                                 /\ t' = (IF test_11 THEN 0 ELSE t)
                                                 /\ UNCHANGED <<x, s, d>>
                                                 /\ Record(<<event>>, FALSE)
                             ELSE /\ LET test_8 == Max({k - 1, 0}) = 2
                                         test_9 == event.kind = "receive" /\ event.actor = "W" /\ event.msg.type = "B"
                                     IN  /\ (test_9 => Assert(t # 2, "after two"))
                                         /\ c' = Tail(c)
                                         /\ h' = (IF x # x THEN IF test_8 THEN <<>> ELSE h ELSE h)
                                         /\ k' = (IF x # x THEN Max({k - 1, 0}) ELSE k)
                                         /\ t' = (IF test_9 THEN 0 ELSE t)
                                         /\ UNCHANGED <<x, s, d>>
                                         /\ Record(<<event>>, FALSE)

Next ==
    \/ \E self \in W: Two(self)
    \/ \E self \in W: On_B(self)
    \/ \E self \in W: On_A(self)

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [ended |-> TRUE]
    /\ was_x' = x
    /\ UNCHANGED <<x, s, c, d, h, k, t>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in W: WF_vars(Two(self) /\ ~ENABLED (Two(self) /\ UNCHANGED vars))
    /\ \A self \in W: WF_vars(On_B(self))
    /\ \A self \in W: WF_vars(On_A(self))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Finish]_vars /\ Fairness

\* m1: k two
m1_k_two == k # 2 \/ x > 0

\* m1: ordered
m1_ordered == Len(h) < 2 \/ h[1] >= h[2]

\* m2 (not pending forever)
m2_not_pending_forever == [](<>(~(t = 1)))

\* z
z == last.ended \/ ((was_x = 2 /\ x # 2) => x = 0)
=========================================================

---- mixed_c02.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT m1_k_two
INVARIANT m1_ordered
INVARIANT z
PROPERTY m2_not_pending_forever
