-------------------- MODULE possible_steps --------------------
\* Possible steps
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Helper == {1}

VARIABLES n, far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i, last, was_n, matched
vars == <<n, far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i, last, was_n, matched>>

Next_Can_Back ==
    /\ n' = 2
    /\ LET k == n' - 1
       IN  /\ (k - 1) \in 0..2
Can_Choose ==
    /\ \E s \in {"paris", "rome"}:
         /\ s # chosen
Can_Next ==
    /\ n < 2
    /\ (n + 1) \in 0..2
Can_Back ==
    /\ n = 2
    /\ LET k == n - 1
       IN  /\ (k - 1) \in 0..2
Can_Checked ==
    /\ n # 1
    /\ (IF n = 2 THEN 0 ELSE 1) # 2
Can_Far ==
    TRUE
Can_Read ==
    /\ log # <<>>
    /\ (LET now == Head(log) IN now = now)
    /\ (LET now_1 == Tail(log) IN now_1 = now_1)
Can_Boss_sign ==
    /\ Boss_pc = "sign"
    /\ n # i
    /\ Len(line) < 1
    /\ IF loop = <<>>
       THEN TRUE
       ELSE /\ n = Head(loop)
Can_Boss_sign_2 ==
    /\ Boss_pc = "sign 2"
    /\ chosen = "rome"
Sends_Boss_sign(Fits(_)) ==
    /\ Boss_pc = "sign"
    /\ n # i
    /\ Len(line) < 1
    /\ IF loop = <<>>
       THEN /\ Fits([kind |-> "send", actor |-> "Boss", id |-> 1, channel |-> "line", msg |-> i])
       ELSE /\ n = Head(loop)
            /\ Fits([kind |-> "send", actor |-> "Boss", id |-> 1, channel |-> "line", msg |-> i])
Was_Can_Back ==
    /\ was_n = 2
    /\ LET k == was_n - 1
       IN  /\ (k - 1) \in 0..2
Was_Can_Next ==
    /\ was_n < 2
    /\ (was_n + 1) \in 0..2
Can_Helper_start(self) ==
    /\ alive[self]
    /\ ~crashed[self]
    /\ Helper_pc[self] = "start"
    /\ job[self] = n
hired == \E h \in Helper: Can_Helper_start(h)

TypeOK ==
    /\ n \in 0..2
    /\ far \in Int
    /\ Len(log) <= 1 /\ log \in Seq(0..2)
    /\ chosen \in {"paris", "rome"}
    /\ job \in [Helper -> 0..2]
    /\ alive \in [Helper -> BOOLEAN]
    /\ crashed \in [Helper -> BOOLEAN]
    /\ Len(line) <= 1 /\ line \in Seq(1..2)
    /\ most \in 0..2

Init ==
    /\ n = 0
    /\ far = 0
    /\ log = <<>>
    /\ chosen = "paris"
    /\ Boss_pc = "start"
    /\ job = [self \in Helper |-> 0]
    /\ Helper_pc = [self \in Helper |-> "start"]
    /\ alive = [self \in Helper |-> FALSE]
    /\ crashed = [self \in Helper |-> FALSE]
    /\ line = <<>>
    /\ most = 0
    /\ loop = none
    /\ i = none
    /\ last = [events |-> <<>>]
    /\ was_n = n
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ was_n' = n
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Checked" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched /\ Next_Can_Back THEN {2} ELSE {})

Choose ==
    /\ \E s \in {"paris", "rome"}:
         /\ s # chosen
         /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Choose"]
            IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
                   THEN /\ IF most < 2
                           THEN /\ chosen' = s
                                /\ most' = Max({most, n})
                                /\ UNCHANGED <<n, far, log, Boss_pc, job, Helper_pc, alive, crashed, line, loop, i>>
                                /\ Record(<<event>>, FALSE)
                           ELSE /\ chosen' = s
                                /\ UNCHANGED <<n, far, log, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                                /\ Record(<<event>>, FALSE)
                   ELSE /\ chosen' = s
                        /\ UNCHANGED <<n, far, log, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                        /\ Record(<<event>>, FALSE)

Next_2 ==
    /\ n < 2
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Next"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ n' = n + 1
                           /\ most' = Max({most, n + 1})
                           /\ UNCHANGED <<far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, loop, i>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ n' = n + 1
                           /\ UNCHANGED <<far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ n' = n + 1
                   /\ UNCHANGED <<far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                   /\ Record(<<event>>, FALSE)

Back ==
    /\ n = 2
    /\ LET k == n - 1
           event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Back"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ n' = k - 1
                           /\ most' = Max({most, k - 1})
                           /\ UNCHANGED <<far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, loop, i>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ n' = k - 1
                           /\ UNCHANGED <<far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ n' = k - 1
                   /\ UNCHANGED <<far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                   /\ Record(<<event>>, FALSE)

Checked ==
    /\ n # 1
    /\ Assert((IF n = 2 THEN 0 ELSE 1) # 2, "never two")
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Checked"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ n' = (IF n = 2 THEN 0 ELSE 1)
                           /\ most' = Max({most, IF n = 2 THEN 0 ELSE 1})
                           /\ UNCHANGED <<far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, loop, i>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ n' = (IF n = 2 THEN 0 ELSE 1)
                           /\ UNCHANGED <<far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ n' = (IF n = 2 THEN 0 ELSE 1)
                   /\ UNCHANGED <<far, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                   /\ Record(<<event>>, FALSE)

Far ==
    /\ IF (far + 1) \in 0..1
       THEN /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Far"]
               IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
                      THEN /\ IF most < 2
                              THEN /\ far' = far + 1
                                   /\ most' = Max({most, n})
                                   /\ UNCHANGED <<n, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, loop, i>>
                                   /\ Record(<<event>>, FALSE)
                              ELSE /\ far' = far + 1
                                   /\ UNCHANGED <<n, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                                   /\ Record(<<event>>, FALSE)
                      ELSE /\ far' = far + 1
                           /\ UNCHANGED <<n, log, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                           /\ Record(<<event>>, FALSE)
       ELSE UNCHANGED vars

Read ==
    /\ log # <<>>
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Read"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ n' = Head(log)
                           /\ log' = Tail(log)
                           /\ most' = Max({most, Head(log)})
                           /\ UNCHANGED <<far, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, loop, i>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ n' = Head(log)
                           /\ log' = Tail(log)
                           /\ UNCHANGED <<far, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ n' = Head(log)
                   /\ log' = Tail(log)
                   /\ UNCHANGED <<far, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                   /\ Record(<<event>>, FALSE)

Log ==
    /\ log = <<>>
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Log"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ n' = 0
                           /\ log' = Append(log, n)
                           /\ most' = Max({most, 0})
                           /\ UNCHANGED <<far, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, loop, i>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ n' = 0
                           /\ log' = Append(log, n)
                           /\ UNCHANGED <<far, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ n' = 0
                   /\ log' = Append(log, n)
                   /\ UNCHANGED <<far, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                   /\ Record(<<event>>, FALSE)

Take ==
    /\ log # <<>>
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Take"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ log' = <<>>
                           /\ most' = Max({most, n})
                           /\ UNCHANGED <<n, far, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, loop, i>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ log' = <<>>
                           /\ UNCHANGED <<n, far, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ log' = <<>>
                   /\ UNCHANGED <<n, far, chosen, Boss_pc, job, Helper_pc, alive, crashed, line, most, loop, i>>
                   /\ Record(<<event>>, FALSE)

Hire ==
    /\ (\E c \in Helper: ~alive[c]) = TRUE
    /\ LET new == Min({c \in Helper: ~alive[c]})
           event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Hire"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ job' = [job EXCEPT ![new] = 1]
                           /\ alive' = [alive EXCEPT ![new] = TRUE]
                           /\ most' = Max({most, n})
                           /\ UNCHANGED <<n, far, log, chosen, Boss_pc, Helper_pc, crashed, line, loop, i>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ job' = [job EXCEPT ![new] = 1]
                           /\ alive' = [alive EXCEPT ![new] = TRUE]
                           /\ UNCHANGED <<n, far, log, chosen, Boss_pc, Helper_pc, crashed, line, most, loop, i>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ job' = [job EXCEPT ![new] = 1]
                   /\ alive' = [alive EXCEPT ![new] = TRUE]
                   /\ UNCHANGED <<n, far, log, chosen, Boss_pc, Helper_pc, crashed, line, most, loop, i>>
                   /\ Record(<<event>>, FALSE)

Boss_start ==
    /\ Boss_pc = "start"
    /\ n = 1
    /\ LET event == [kind |-> "step", actor |-> "Boss", id |-> 1, name |-> "start"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ LET new_most == Max({most, n})
                              IN  /\ Boss_pc' = "sign"
                                  /\ most' = new_most
                                  /\ loop' = <<2>>
                                  /\ i' = 1
                                  /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, line>>
                                  /\ Record(<<event>>, FALSE)
                      ELSE /\ Boss_pc' = "sign"
                           /\ loop' = <<2>>
                           /\ i' = 1
                           /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, line, most>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ Boss_pc' = "sign"
                   /\ loop' = <<2>>
                   /\ i' = 1
                   /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, line, most>>
                   /\ Record(<<event>>, FALSE)

Boss_sign ==
    /\ Boss_pc = "sign"
    /\ n # i
    /\ Len(line) < 1
    /\ IF loop = <<>>
       THEN /\ LET event == [kind |-> "step", actor |-> "Boss", id |-> 1, name |-> "sign"]
               IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
                      THEN /\ IF most < 2
                              THEN /\ Boss_pc' = "sign 2"
                                   /\ line' = Append(line, i)
                                   /\ most' = Max({most, n})
                                   /\ loop' = none
                                   /\ i' = none
                                   /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed>>
                                   /\ Record(<<event, [kind |-> "send", actor |-> "Boss", id |-> 1, channel |-> "line", msg |-> i]>>, FALSE)
                              ELSE /\ Boss_pc' = "sign 2"
                                   /\ line' = Append(line, i)
                                   /\ loop' = none
                                   /\ i' = none
                                   /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, most>>
                                   /\ Record(<<event, [kind |-> "send", actor |-> "Boss", id |-> 1, channel |-> "line", msg |-> i]>>, FALSE)
                      ELSE /\ Boss_pc' = "sign 2"
                           /\ line' = Append(line, i)
                           /\ loop' = none
                           /\ i' = none
                           /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, most>>
                           /\ Record(<<event, [kind |-> "send", actor |-> "Boss", id |-> 1, channel |-> "line", msg |-> i]>>, FALSE)
       ELSE /\ n = Head(loop)
            /\ LET event == [kind |-> "step", actor |-> "Boss", id |-> 1, name |-> "sign"]
               IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
                      THEN /\ IF most < 2
                              THEN /\ Boss_pc' = "sign"
                                   /\ line' = Append(line, i)
                                   /\ most' = Max({most, n})
                                   /\ loop' = Tail(loop)
                                   /\ i' = Head(loop)
                                   /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed>>
                                   /\ Record(<<event, [kind |-> "send", actor |-> "Boss", id |-> 1, channel |-> "line", msg |-> i]>>, FALSE)
                              ELSE /\ Boss_pc' = "sign"
                                   /\ line' = Append(line, i)
                                   /\ loop' = Tail(loop)
                                   /\ i' = Head(loop)
                                   /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, most>>
                                   /\ Record(<<event, [kind |-> "send", actor |-> "Boss", id |-> 1, channel |-> "line", msg |-> i]>>, FALSE)
                      ELSE /\ Boss_pc' = "sign"
                           /\ line' = Append(line, i)
                           /\ loop' = Tail(loop)
                           /\ i' = Head(loop)
                           /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, most>>
                           /\ Record(<<event, [kind |-> "send", actor |-> "Boss", id |-> 1, channel |-> "line", msg |-> i]>>, FALSE)

Boss_sign_2 ==
    /\ Boss_pc = "sign 2"
    /\ chosen = "rome"
    /\ LET event == [kind |-> "step", actor |-> "Boss", id |-> 1, name |-> "sign"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ Boss_pc' = "Done"
                           /\ most' = Max({most, n})
                           /\ loop' = none
                           /\ i' = none
                           /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, line>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ Boss_pc' = "Done"
                           /\ loop' = none
                           /\ i' = none
                           /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, line, most>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ Boss_pc' = "Done"
                   /\ loop' = none
                   /\ i' = none
                   /\ UNCHANGED <<n, far, log, chosen, job, Helper_pc, alive, crashed, line, most>>
                   /\ Record(<<event>>, FALSE)

Boss_process ==
    \/ Boss_start
    \/ Boss_sign
    \/ Boss_sign_2

Helper_start(self) ==
    /\ alive[self]
    /\ ~crashed[self]
    /\ Helper_pc[self] = "start"
    /\ job[self] = n
    /\ LET event == [kind |-> "step", actor |-> "Helper", id |-> self, name |-> "start"]
       IN  /\ IF event.kind = "step" /\ event.name = "Next" /\ event.actor = none
              THEN /\ IF most < 2
                      THEN /\ job' = [job EXCEPT ![self] = 0]
                           /\ Helper_pc' = [Helper_pc EXCEPT ![self] = "start"]
                           /\ alive' = [alive EXCEPT ![self] = FALSE]
                           /\ most' = Max({most, n})
                           /\ UNCHANGED <<n, far, log, chosen, Boss_pc, crashed, line, loop, i>>
                           /\ Record(<<event>>, FALSE)
                      ELSE /\ job' = [job EXCEPT ![self] = 0]
                           /\ Helper_pc' = [Helper_pc EXCEPT ![self] = "start"]
                           /\ alive' = [alive EXCEPT ![self] = FALSE]
                           /\ UNCHANGED <<n, far, log, chosen, Boss_pc, crashed, line, most, loop, i>>
                           /\ Record(<<event>>, FALSE)
              ELSE /\ job' = [job EXCEPT ![self] = 0]
                   /\ Helper_pc' = [Helper_pc EXCEPT ![self] = "start"]
                   /\ alive' = [alive EXCEPT ![self] = FALSE]
                   /\ UNCHANGED <<n, far, log, chosen, Boss_pc, crashed, line, most, loop, i>>
                   /\ Record(<<event>>, FALSE)

Helper_process(self) ==
    \/ Helper_start(self)

Crash(self) ==
    /\ alive[self]
    /\ ~crashed[self]
    /\ crashed' = [crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<n, far, log, chosen, Boss_pc, job, Helper_pc, alive, line, most, loop, i>>
    /\ Record(<<>>, FALSE)

Next ==
    \/ Choose
    \/ Next_2
    \/ Back
    \/ Checked
    \/ Far
    \/ Read
    \/ Log
    \/ Take
    \/ Hire
    \/ Boss_process
    \/ \E self \in Helper: Helper_process(self)
    \/ \E self \in Helper: Crash(self)

Spec == Init /\ [][Next]_vars

\* choice
choice == Can_Choose

\* a condition
a_condition == Can_Next = (n < 2)

\* two changes
two_changes == Can_Back = (n = 2)

\* both sides
both_sides == Can_Checked = (n # 1)

\* past the bound
past_the_bound == Can_Far

\* a list
a_list == Can_Read = (log # <<>>)

\* a step with two places
a_step_with_two_places == (Can_Boss_sign \/ Can_Boss_sign_2) => Boss_pc \in {"sign 2", "sign"}

\* the first round
\* Possible if TLC finds this violated.
the_first_round == TypeOK => ~Sends_Boss_sign(LAMBDA e: e.kind = "send" /\ e.actor = "Boss" /\ e.id = 1 /\ e.msg = 1)

\* never a zero, nor two at first
never_a_zero_nor_two_at_first == n < 2 => ~Sends_Boss_sign(LAMBDA e: e.kind = "send" /\ e.actor = "Boss" /\ e.id = 1 /\ 2 - (2 * n) = 2 - (2 * n) /\ e.msg = 2 - (2 * n))

\* before
before == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Back" /\ e.actor = none) => (Was_Can_Back /\ ~Was_Can_Next)

\* after
after == 2 \notin matched

\* a helper
a_helper == hired => n \in 0..2

\* no helper
\* Possible if TLC finds this violated.
no_helper == TypeOK => ~(~hired)
==============================================================

---- possible_steps.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT choice
INVARIANT a_condition
INVARIANT two_changes
INVARIANT both_sides
INVARIANT past_the_bound
INVARIANT a_list
INVARIANT a_step_with_two_places
INVARIANT never_a_zero_nor_two_at_first
INVARIANT before
INVARIANT after
INVARIANT a_helper

---- possible_steps_the_first_round.cfg: the first round
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT the_first_round

---- possible_steps_no_helper.cfg: no helper
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT no_helper
