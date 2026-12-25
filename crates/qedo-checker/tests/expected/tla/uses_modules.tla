-------------------- MODULE uses_modules --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Box_Worker == {1}
Small_Owner == {1}

VARIABLES held, kinds, Box_held, Box_rec, Box_m, Small_n, busy, t, Box_Worker_pc, Small_Owner_pc, Box_wire, n, loop, Box_i, last, was_Box_held, matched
vars == <<held, kinds, Box_held, Box_rec, Box_m, Small_n, busy, t, Box_Worker_pc, Small_Owner_pc, Box_wire, n, loop, Box_i, last, was_Box_held, matched>>

RECURSIVE Box_deep(_)
Box_full == Box_held = 2
Small_there(Small_k) == Small_k = 1
Box_more_(Box_n) == Min({Box_n + 1, 2})
Box_deep(Box_n) == IF Box_n = 0 THEN 0 ELSE Box_deep(Box_n - 1) + 1
full == held = 1

TypeOK ==
    /\ held \in 0..1
    /\ kinds \in SUBSET {"Box.small", "Box.big"}
    /\ Box_held \in 0..2
    /\ Box_rec \in [left: 0..2, kind: {"Box.small", "Box.big"}]
    /\ Box_m \in [{"Box.small", "Box.big"} -> 0..1]
    /\ Small_n \in 0..1
    /\ busy \in [Box_Worker -> BOOLEAN]
    /\ t \in [Box_Worker -> (0..1) \cup {none}]
    /\ Len(Box_wire) <= 1 /\ Box_wire \in Seq([type: {"Box.Put"}, n: 0..2] \cup [type: {"Box.Take"}])
    /\ n \in 0..2

Init ==
    /\ held = 0
    /\ kinds = {}
    /\ Box_held = 0
    /\ Box_rec = [left |-> 0, kind |-> "Box.small"]
    /\ Box_m = [x \in {"Box.small", "Box.big"} |-> 0]
    /\ Small_n = 0
    /\ busy = [self \in Box_Worker |-> FALSE]
    /\ t = [self \in Box_Worker |-> none]
    /\ Box_Worker_pc = [self \in Box_Worker |-> "start"]
    /\ Small_Owner_pc = [self \in Small_Owner |-> "start"]
    /\ Box_wire = <<>>
    /\ n = 0
    /\ loop = [self \in Box_Worker |-> none]
    /\ Box_i = [self \in Box_Worker |-> none]
    /\ last = [ended |-> FALSE]
    /\ was_Box_held = Box_held
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [ended |-> FALSE]
    /\ was_Box_held' = Box_held
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "rest" /\ e.actor = "Box.Worker" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "rest" /\ e.actor = "Box.Worker" /\ e.id = 1) THEN {2} ELSE {}) \cup (matched \cap {1})

Both ==
    /\ Box_full /\ Small_there(Small_n)
    /\ held' = 1
    /\ kinds' = kinds \cup {"Box.big"}
    /\ UNCHANGED <<Box_held, Box_rec, Box_m, Small_n, busy, t, Box_Worker_pc, Small_Owner_pc, Box_wire, n, loop, Box_i>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Both"]>>, FALSE)

Box_Fill ==
    /\ \E Box_q \in {0, 1}:
         /\ LET Box_more == Box_more_(Box_held)
            IN  /\ Box_held' = Box_more
                /\ Box_rec' = [Box_rec EXCEPT !.left = IF Box_q = 1 THEN Box_deep(Box_more) ELSE 0]
                /\ UNCHANGED <<held, kinds, Box_m, Small_n, busy, t, Box_Worker_pc, Small_Owner_pc, Box_wire, n, loop, Box_i>>
                /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Box.Fill"]>>, FALSE)

Box_Sender ==
    /\ \E Box_p \in {[type |-> "Box.Put", n |-> 0], [type |-> "Box.Take"]}:
         /\ Len(Box_wire) < 1
         /\ Box_wire' = Append(Box_wire, Box_p)
         /\ UNCHANGED <<held, kinds, Box_held, Box_rec, Box_m, Small_n, busy, t, Box_Worker_pc, Small_Owner_pc, n, loop, Box_i>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Box.Sender"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "Box.wire", msg |-> Box_p]>>, FALSE)

Box_Worker_start(self) ==
    /\ Box_Worker_pc[self] = "start"
    /\ Box_wire # <<>>
    /\ LET msg == Head(Box_wire)
       IN  /\ msg.type = "Box.Put"
           /\ \E Box_kk \in {"Box.small", "Box.big"}:
                /\ LET event == [kind |-> "receive", actor |-> "Box.Worker", id |-> self, channel |-> "Box.wire", msg |-> msg]
                       test == event.kind = "receive" /\ event.actor = "Box.Worker" /\ event.msg.type = "Box.Take"
                   IN  /\ Box_m' = [Box_m EXCEPT ![Box_kk] = 1 - Box_m[Box_kk]]
                       /\ busy' = [busy EXCEPT ![self] = TRUE]
                       /\ t' = [t EXCEPT ![self] = 1]
                       /\ Box_Worker_pc' = [Box_Worker_pc EXCEPT ![self] = "rest"]
                       /\ Box_wire' = Tail(Box_wire)
                       /\ n' = (IF test THEN 1 ELSE n)
                       /\ loop' = [loop EXCEPT ![self] = none]
                       /\ Box_i' = [Box_i EXCEPT ![self] = none]
                       /\ UNCHANGED <<held, kinds, Box_held, Box_rec, Small_n, Small_Owner_pc>>
                       /\ Record(<<[kind |-> "step", actor |-> "Box.Worker", id |-> self, name |-> "start"], event>>, FALSE)

Box_Worker_rest(self) ==
    /\ Box_Worker_pc[self] = "rest"
    /\ busy' = [busy EXCEPT ![self] = FALSE]
    /\ Box_Worker_pc' = [Box_Worker_pc EXCEPT ![self] = "again_"]
    /\ loop' = [loop EXCEPT ![self] = <<1>>]
    /\ Box_i' = [Box_i EXCEPT ![self] = 0]
    /\ UNCHANGED <<held, kinds, Box_held, Box_rec, Box_m, Small_n, t, Small_Owner_pc, Box_wire, n>>
    /\ Record(<<[kind |-> "step", actor |-> "Box.Worker", id |-> self, name |-> "rest"]>>, FALSE)

Box_Worker_again_(self) ==
    /\ Box_Worker_pc[self] = "again_"
    /\ IF loop[self] = <<>>
       THEN /\ Box_wire # <<>>
            /\ LET msg == Head(Box_wire)
               IN  /\ msg.type = "Box.Put"
                   /\ \E Box_kk \in {"Box.small", "Box.big"}:
                        /\ LET event == [kind |-> "receive", actor |-> "Box.Worker", id |-> self, channel |-> "Box.wire", msg |-> msg]
                               test_1 == event.kind = "receive" /\ event.actor = "Box.Worker" /\ event.msg.type = "Box.Take"
                           IN  /\ Box_m' = [Box_m EXCEPT ![Box_kk] = 1 - Box_m[Box_kk]]
                               /\ busy' = [busy EXCEPT ![self] = TRUE]
                               /\ t' = [t EXCEPT ![self] = 1]
                               /\ Box_Worker_pc' = [Box_Worker_pc EXCEPT ![self] = "rest"]
                               /\ Box_wire' = Tail(Box_wire)
                               /\ n' = (IF test_1 THEN 1 ELSE n)
                               /\ loop' = [loop EXCEPT ![self] = none]
                               /\ Box_i' = [Box_i EXCEPT ![self] = none]
                               /\ UNCHANGED <<held, kinds, Box_held, Box_rec, Small_n, Small_Owner_pc>>
                               /\ Record(<<[kind |-> "step", actor |-> "Box.Worker", id |-> self, name |-> "again_"], event>>, FALSE)
       ELSE /\ Box_Worker_pc' = [Box_Worker_pc EXCEPT ![self] = "again_"]
            /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
            /\ Box_i' = [Box_i EXCEPT ![self] = Head(loop[self])]
            /\ UNCHANGED <<held, kinds, Box_held, Box_rec, Box_m, Small_n, busy, t, Small_Owner_pc, Box_wire, n>>
            /\ Record(<<[kind |-> "step", actor |-> "Box.Worker", id |-> self, name |-> "again_"]>>, FALSE)

Box_Worker_process(self) ==
    \/ Box_Worker_start(self)
    \/ Box_Worker_rest(self)
    \/ Box_Worker_again_(self)

On_Box_Take(self) ==
    /\ Box_wire # <<>>
    /\ LET msg == Head(Box_wire)
       IN  /\ msg.type = "Box.Take"
           /\ LET event == [kind |-> "receive", actor |-> "Box.Worker", id |-> self, channel |-> "Box.wire", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "Box.Worker" /\ event.msg.type = "Box.Take"
              IN  /\ Box_held' = 0
                  /\ Box_wire' = Tail(Box_wire)
                  /\ n' = (IF test THEN 1 ELSE n)
                  /\ UNCHANGED <<held, kinds, Box_rec, Box_m, Small_n, busy, t, Box_Worker_pc, Small_Owner_pc, loop, Box_i>>
                  /\ Record(<<event>>, FALSE)

Small_Owner_start(self) ==
    /\ Small_Owner_pc[self] = "start"
    /\ Small_n' = 1 - Small_n
    /\ Small_Owner_pc' = [Small_Owner_pc EXCEPT ![self] = "half"]
    /\ UNCHANGED <<held, kinds, Box_held, Box_rec, Box_m, busy, t, Box_Worker_pc, Box_wire, n, loop, Box_i>>
    /\ Record(<<[kind |-> "step", actor |-> "Small.Owner", id |-> self, name |-> "start"]>>, FALSE)

Small_Owner_half(self) ==
    /\ Small_Owner_pc[self] = "half"
    /\ Small_there(Small_n)
    /\ Small_n' = 0
    /\ Small_Owner_pc' = [Small_Owner_pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED <<held, kinds, Box_held, Box_rec, Box_m, busy, t, Box_Worker_pc, Box_wire, n, loop, Box_i>>
    /\ Record(<<[kind |-> "step", actor |-> "Small.Owner", id |-> self, name |-> "half"]>>, FALSE)

Small_Owner_process(self) ==
    \/ Small_Owner_start(self)
    \/ Small_Owner_half(self)

Tick ==
    /\ (\E c \in Box_Worker: (t[c] # none /\ t[c] > 0))
    /\ t' = [c \in Box_Worker |-> IF (t[c] # none /\ t[c] > 0) THEN t[c] - 1 ELSE t[c]]
    /\ UNCHANGED <<held, kinds, Box_held, Box_rec, Box_m, Small_n, busy, Box_Worker_pc, Small_Owner_pc, Box_wire, n, loop, Box_i>>
    /\ Record(<<>>, FALSE)

Next ==
    \/ Both
    \/ Box_Fill
    \/ Box_Sender
    \/ \E self \in Box_Worker: Box_Worker_process(self)
    \/ \E self \in Box_Worker: On_Box_Take(self)
    \/ \E self \in Small_Owner: Small_Owner_process(self)
    \/ Tick

\* The run may stop here, so this is no deadlock.
Ended == (\A c \in Box_Worker: Box_Worker_pc[c] = "Done") /\ (\A c \in Small_Owner: Small_Owner_pc[c] = "Done")
Terminating == Ended /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [ended |-> TRUE]
    /\ was_Box_held' = Box_held
    /\ UNCHANGED <<held, kinds, Box_held, Box_rec, Box_m, Small_n, busy, t, Box_Worker_pc, Small_Owner_pc, Box_wire, n, loop, Box_i, matched>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Both /\ ~ENABLED (Both /\ UNCHANGED vars))
    /\ WF_vars(Box_Fill /\ ~ENABLED (Box_Fill /\ UNCHANGED vars))
    /\ WF_vars(Box_Sender /\ ~ENABLED (Box_Sender /\ UNCHANGED vars))
    /\ \A self \in Box_Worker: WF_vars(Box_Worker_process(self) /\ ~ENABLED (Box_Worker_process(self) /\ UNCHANGED vars))
    /\ \A self \in Box_Worker: WF_vars(On_Box_Take(self))
    /\ \A self \in Small_Owner: WF_vars(Small_Owner_process(self))
    /\ WF_vars(Tick)
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* Watch (Box): few
Watch_Box_few == n <= 2

\* both
\* Possible if TLC finds this violated.
both == TypeOK => ~full

\* kinds
kinds_2 == \A k \in {"Box.small", "Box.big"}: Box_m[k] <= 1

\* was
was == last.ended \/ (Box_held >= was_Box_held \/ Box_held = 0)

\* half
half == <>((\A o \in Small_Owner: ~(Small_Owner_pc[o] = "half")) = TRUE)

\* small (Box)
small_Box == Box_held <= 2

\* order (Box)
order_Box == 2 \notin matched

\* low (Small)
low_Small == Small_n <= 1
============================================================

---- uses_modules.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT Watch_Box_few
INVARIANT kinds_2
INVARIANT was
INVARIANT small_Box
INVARIANT order_Box
INVARIANT low_Small
PROPERTY half

---- uses_modules_both.cfg: both
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT both
