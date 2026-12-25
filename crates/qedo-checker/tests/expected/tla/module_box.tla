-------------------- MODULE module_box --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Worker == {1}

VARIABLES held, rec, m, busy, t, pc, wire, n, loop, i, matched
vars == <<held, rec, m, busy, t, pc, wire, n, loop, i, matched>>

RECURSIVE deep(_)
more_(n_1) == Min({n_1 + 1, 2})
deep(n_1) == IF n_1 = 0 THEN 0 ELSE deep(n_1 - 1) + 1
full == held = 2

TypeOK ==
    /\ held \in 0..2
    /\ rec \in [left: 0..2, kind: {"small", "big"}]
    /\ m \in [{"small", "big"} -> 0..1]
    /\ busy \in [Worker -> BOOLEAN]
    /\ t \in [Worker -> (0..1) \cup {none}]
    /\ Len(wire) <= 1 /\ wire \in Seq([type: {"Put"}, n: 0..2] \cup [type: {"Take"}])
    /\ n \in 0..2

Init ==
    /\ held = 0
    /\ rec = [left |-> 0, kind |-> "small"]
    /\ m = [x \in {"small", "big"} |-> 0]
    /\ busy = [self \in Worker |-> FALSE]
    /\ t = [self \in Worker |-> none]
    /\ pc = [self \in Worker |-> "start"]
    /\ wire = <<>>
    /\ n = 0
    /\ loop = [self \in Worker |-> none]
    /\ i = [self \in Worker |-> none]
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "rest" /\ e.actor = "Worker" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "rest" /\ e.actor = "Worker" /\ e.id = 1) THEN {2} ELSE {}) \cup (matched \cap {1})

Fill ==
    /\ \E q \in {0, 1}:
         /\ LET new_rec == IF q = 1 THEN deep(more_(held)) ELSE 0
            IN  /\ held' = more_(held)
                /\ rec' = [rec EXCEPT !.left = new_rec]
                /\ UNCHANGED <<m, busy, t, pc, wire, n, loop, i>>
                /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Fill"]>>, FALSE)

Sender ==
    /\ \E p \in {[type |-> "Put", n |-> 0], [type |-> "Take"]}:
         /\ Len(wire) < 1
         /\ wire' = Append(wire, p)
         /\ UNCHANGED <<held, rec, m, busy, t, pc, n, loop, i>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Sender"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "wire", msg |-> p]>>, FALSE)

Worker_start(self) ==
    /\ pc[self] = "start"
    /\ wire # <<>>
    /\ LET msg == Head(wire)
       IN  /\ msg.type = "Put"
           /\ \E kk \in {"small", "big"}:
                /\ LET event == [kind |-> "receive", actor |-> "Worker", id |-> self, channel |-> "wire", msg |-> msg]
                       test == event.kind = "receive" /\ event.actor = "Worker" /\ event.msg.type = "Take"
                   IN  /\ m' = [m EXCEPT ![kk] = 1 - m[kk]]
                       /\ busy' = [busy EXCEPT ![self] = TRUE]
                       /\ t' = [t EXCEPT ![self] = 1]
                       /\ pc' = [pc EXCEPT ![self] = "rest"]
                       /\ wire' = Tail(wire)
                       /\ n' = (IF test THEN 1 ELSE n)
                       /\ loop' = [loop EXCEPT ![self] = none]
                       /\ i' = [i EXCEPT ![self] = none]
                       /\ UNCHANGED <<held, rec>>
                       /\ Record(<<[kind |-> "step", actor |-> "Worker", id |-> self, name |-> "start"], event>>, FALSE)

Worker_rest(self) ==
    /\ pc[self] = "rest"
    /\ busy' = [busy EXCEPT ![self] = FALSE]
    /\ pc' = [pc EXCEPT ![self] = "again_"]
    /\ loop' = [loop EXCEPT ![self] = <<1>>]
    /\ i' = [i EXCEPT ![self] = 0]
    /\ UNCHANGED <<held, rec, m, t, wire, n>>
    /\ Record(<<[kind |-> "step", actor |-> "Worker", id |-> self, name |-> "rest"]>>, FALSE)

Worker_again_(self) ==
    /\ pc[self] = "again_"
    /\ IF loop[self] = <<>>
       THEN /\ wire # <<>>
            /\ LET msg == Head(wire)
               IN  /\ msg.type = "Put"
                   /\ \E kk \in {"small", "big"}:
                        /\ LET event == [kind |-> "receive", actor |-> "Worker", id |-> self, channel |-> "wire", msg |-> msg]
                               test_1 == event.kind = "receive" /\ event.actor = "Worker" /\ event.msg.type = "Take"
                           IN  /\ m' = [m EXCEPT ![kk] = 1 - m[kk]]
                               /\ busy' = [busy EXCEPT ![self] = TRUE]
                               /\ t' = [t EXCEPT ![self] = 1]
                               /\ pc' = [pc EXCEPT ![self] = "rest"]
                               /\ wire' = Tail(wire)
                               /\ n' = (IF test_1 THEN 1 ELSE n)
                               /\ loop' = [loop EXCEPT ![self] = none]
                               /\ i' = [i EXCEPT ![self] = none]
                               /\ UNCHANGED <<held, rec>>
                               /\ Record(<<[kind |-> "step", actor |-> "Worker", id |-> self, name |-> "again_"], event>>, FALSE)
       ELSE /\ pc' = [pc EXCEPT ![self] = "again_"]
            /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
            /\ i' = [i EXCEPT ![self] = Head(loop[self])]
            /\ UNCHANGED <<held, rec, m, busy, t, wire, n>>
            /\ Record(<<[kind |-> "step", actor |-> "Worker", id |-> self, name |-> "again_"]>>, FALSE)

Worker_process(self) ==
    \/ Worker_start(self)
    \/ Worker_rest(self)
    \/ Worker_again_(self)

On_Take(self) ==
    /\ wire # <<>>
    /\ LET msg == Head(wire)
       IN  /\ msg.type = "Take"
           /\ LET event == [kind |-> "receive", actor |-> "Worker", id |-> self, channel |-> "wire", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "Worker" /\ event.msg.type = "Take"
              IN  /\ held' = 0
                  /\ wire' = Tail(wire)
                  /\ n' = (IF test THEN 1 ELSE n)
                  /\ UNCHANGED <<rec, m, busy, t, pc, loop, i>>
                  /\ Record(<<event>>, FALSE)

Tick ==
    /\ (\E c \in Worker: (t[c] # none /\ t[c] > 0))
    /\ t' = [c \in Worker |-> IF (t[c] # none /\ t[c] > 0) THEN t[c] - 1 ELSE t[c]]
    /\ UNCHANGED <<held, rec, m, busy, pc, wire, n, loop, i>>
    /\ Record(<<>>, FALSE)

Next ==
    \/ Fill
    \/ Sender
    \/ \E self \in Worker: Worker_process(self)
    \/ \E self \in Worker: On_Take(self)
    \/ Tick

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Worker: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* Watch: few
Watch_few == n <= 2

\* small
small == held <= 2

\* fills
\* Possible if TLC finds this violated.
fills == TypeOK => ~full

\* order
order == 2 \notin matched
==========================================================

---- module_box.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT Watch_few
INVARIANT small
INVARIANT order

---- module_box_fills.cfg: fills
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT fills
