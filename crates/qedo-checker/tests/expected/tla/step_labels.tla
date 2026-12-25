-------------------- MODULE step_labels --------------------
\* Steps with several names
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
B == 1..2

VARIABLES n, up, x, pick_, A_pc, got, B_pc, C_pc, D_pc, last
vars == <<n, up, x, pick_, A_pc, got, B_pc, C_pc, D_pc, last>>

TypeOK ==
    /\ n \in 0..3
    /\ up \in BOOLEAN
    /\ x \in 0..3
    /\ pick_ \in 1..3
    /\ got \in [B -> 0..2]

Init ==
    /\ n = 0
    /\ up = FALSE
    /\ x = 0
    /\ pick_ \in 1..3
    /\ A_pc = "start"
    /\ got = [self \in B |-> 0]
    /\ B_pc = [self \in B |-> "start"]
    /\ C_pc = "start"
    /\ D_pc = "start"
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

A_start ==
    /\ A_pc = "start"
    /\ IF ~up
       THEN /\ up' = (~up)
            /\ A_pc' = "rose"
            /\ UNCHANGED <<n, x, pick_, got, B_pc, C_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "start"]>>, FALSE)
       ELSE /\ n' = (n + 1) % 4
            /\ up' = (~up)
            /\ A_pc' = "fell"
            /\ UNCHANGED <<x, pick_, got, B_pc, C_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "start"]>>, FALSE)

A_fell ==
    /\ A_pc = "fell"
    /\ IF ~up
       THEN /\ up' = (~up)
            /\ A_pc' = "rose"
            /\ UNCHANGED <<n, x, pick_, got, B_pc, C_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "fell"]>>, FALSE)
       ELSE /\ n' = (n + 1) % 4
            /\ up' = (~up)
            /\ A_pc' = "fell"
            /\ UNCHANGED <<x, pick_, got, B_pc, C_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "fell"]>>, FALSE)

A_rose ==
    /\ A_pc = "rose"
    /\ IF ~up
       THEN /\ up' = (~up)
            /\ A_pc' = "rose"
            /\ UNCHANGED <<n, x, pick_, got, B_pc, C_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "rose"]>>, FALSE)
       ELSE /\ n' = (n + 1) % 4
            /\ up' = (~up)
            /\ A_pc' = "fell"
            /\ UNCHANGED <<x, pick_, got, B_pc, C_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "rose"]>>, FALSE)

A_process ==
    \/ A_start
    \/ A_fell
    \/ A_rose

B_start(self) ==
    /\ B_pc[self] = "start"
    /\ IF n = 0
       THEN /\ got' = [got EXCEPT ![self] = 1]
            /\ B_pc' = [B_pc EXCEPT ![self] = "first"]
            /\ UNCHANGED <<n, up, x, pick_, A_pc, C_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "start"]>>, FALSE)
       ELSE /\ got' = [got EXCEPT ![self] = 2]
            /\ B_pc' = [B_pc EXCEPT ![self] = "second"]
            /\ UNCHANGED <<n, up, x, pick_, A_pc, C_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "start"]>>, FALSE)

B_second(self) ==
    /\ B_pc[self] = "second"
    /\ got' = [got EXCEPT ![self] = 0]
    /\ B_pc' = [B_pc EXCEPT ![self] = "finished"]
    /\ UNCHANGED <<n, up, x, pick_, A_pc, C_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "second"]>>, FALSE)

B_finished(self) ==
    /\ B_pc[self] = "finished"
    /\ B_pc' = [B_pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED <<n, up, x, pick_, A_pc, got, C_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "finished"]>>, FALSE)

B_first(self) ==
    /\ B_pc[self] = "first"
    /\ got' = [got EXCEPT ![self] = 0]
    /\ B_pc' = [B_pc EXCEPT ![self] = "finished"]
    /\ UNCHANGED <<n, up, x, pick_, A_pc, C_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "first"]>>, FALSE)

B_process(self) ==
    \/ B_start(self)
    \/ B_second(self)
    \/ B_finished(self)
    \/ B_first(self)

C_start ==
    /\ C_pc = "start"
    /\ IF pick_ = 1
       THEN /\ x' = 1
            /\ C_pc' = "p"
            /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "start"]>>, FALSE)
       ELSE /\ IF pick_ = 2
               THEN /\ x' = 2
                    /\ C_pc' = "line 47"
                    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "start"]>>, FALSE)
               ELSE /\ x' = 3
                    /\ C_pc' = "q"
                    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "start"]>>, FALSE)

C_q ==
    /\ C_pc = "q"
    /\ x' = 0
    /\ C_pc' = "line 49"
    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "q"]>>, FALSE)

C_line_49 ==
    /\ C_pc = "line 49"
    /\ IF pick_ = 1
       THEN /\ x' = 1
            /\ C_pc' = "r"
            /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "line 49"]>>, FALSE)
       ELSE /\ IF pick_ = 2
               THEN /\ x' = 3
                    /\ C_pc' = "s"
                    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "line 49"]>>, FALSE)
               ELSE /\ x' = 2
                    /\ C_pc' = "line 59"
                    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "line 49"]>>, FALSE)

C_line_59 ==
    /\ C_pc = "line 59"
    /\ x' = 0
    /\ C_pc' = "over"
    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "line 59"]>>, FALSE)

C_over ==
    /\ C_pc = "over"
    /\ C_pc' = "Done"
    /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "over"]>>, FALSE)

C_s ==
    /\ C_pc = "s"
    /\ x' = 0
    /\ C_pc' = "over"
    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "s"]>>, FALSE)

C_r ==
    /\ C_pc = "r"
    /\ x' = 0
    /\ C_pc' = "over"
    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "r"]>>, FALSE)

C_line_47 ==
    /\ C_pc = "line 47"
    /\ x' = 0
    /\ C_pc' = "line 49"
    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "line 47"]>>, FALSE)

C_p ==
    /\ C_pc = "p"
    /\ x' = 0
    /\ C_pc' = "line 49"
    /\ UNCHANGED <<n, up, pick_, A_pc, got, B_pc, D_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "p"]>>, FALSE)

C_process ==
    \/ C_start
    \/ C_q
    \/ C_line_49
    \/ C_line_59
    \/ C_over
    \/ C_s
    \/ C_r
    \/ C_line_47
    \/ C_p

D_start ==
    /\ D_pc = "start"
    /\ IF pick_ = 1
       THEN /\ D_pc' = "up"
            /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, C_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "start"]>>, FALSE)
       ELSE /\ IF pick_ = 2
               THEN /\ D_pc' = "down"
                    /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, C_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "start"]>>, FALSE)
               ELSE /\ D_pc' = "start"
                    /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, C_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "start"]>>, FALSE)

D_down ==
    /\ D_pc = "down"
    /\ IF pick_ = 1
       THEN /\ D_pc' = "up"
            /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, C_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "down"]>>, FALSE)
       ELSE /\ IF pick_ = 2
               THEN /\ D_pc' = "down"
                    /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, C_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "down"]>>, FALSE)
               ELSE /\ D_pc' = "start"
                    /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, C_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "down"]>>, FALSE)

D_up ==
    /\ D_pc = "up"
    /\ IF pick_ = 1
       THEN /\ D_pc' = "up"
            /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, C_pc>>
            /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "up"]>>, FALSE)
       ELSE /\ IF pick_ = 2
               THEN /\ D_pc' = "down"
                    /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, C_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "up"]>>, FALSE)
               ELSE /\ D_pc' = "start"
                    /\ UNCHANGED <<n, up, x, pick_, A_pc, got, B_pc, C_pc>>
                    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "up"]>>, FALSE)

D_process ==
    \/ D_start
    \/ D_down
    \/ D_up

Next ==
    \/ A_process
    \/ \E self \in B: B_process(self)
    \/ C_process
    \/ D_process

\* The run may stop here, so this is no deadlock.
Ended == A_pc = "Done" /\ (\A c \in B: B_pc[c] = "Done") /\ C_pc = "Done" /\ D_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* rose
rose == A_pc = "rose" => up

\* fell
fell == A_pc = "fell" => ~up

\* last
last_2 == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "rose" /\ e.actor = "A" /\ e.id = 1) => ~up

\* first
first == \A b \in B: B_pc[b] = "first" => got[b] = 1

\* second
second == \A b \in B: B_pc[b] = "second" => got[b] = 2

\* apart
apart == ~(\A b \in B: B_pc[b] = "first" /\ B_pc[b] = "second")

\* both
\* Possible if TLC finds this violated.
both == TypeOK => ~((\E b \in B: B_pc[b] = "first") /\ (\E b \in B: B_pc[b] = "second"))

\* p
p == C_pc = "p" => x = 1

\* q
q == C_pc = "q" => x = 3

\* r
r == C_pc = "r" => x = 1

\* s
s == C_pc = "s" => x = 3

\* again
again == pick_ = 3 => D_pc = "start"

\* up
\* Possible if TLC finds this violated.
up_2 == TypeOK => ~(D_pc = "up" /\ pick_ = 1)

\* not down
not_down == D_pc = "down" => pick_ = 2
===========================================================

---- step_labels.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT rose
INVARIANT fell
INVARIANT last_2
INVARIANT first
INVARIANT second
INVARIANT apart
INVARIANT p
INVARIANT q
INVARIANT r
INVARIANT s
INVARIANT again
INVARIANT not_down

---- step_labels_both.cfg: both
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT both

---- step_labels_up_2.cfg: up
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT up_2
