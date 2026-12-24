-------------------- MODULE ignore_one_copy --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

P == {1}

VARIABLES n, box
vars == <<n, box>>

TypeOK ==
    /\ n \in 0..2
    /\ \A c \in P: Len(box[c]) <= 1 /\ box[c] \in Seq([type: {"Ping"}] \cup [type: {"Noise"}] \cup [type: {"Hum"}, n: 0..1])

Init ==
    /\ n = 0
    /\ box = [self \in P |-> <<>>]

Env ==
    /\ n < 2
    /\ Assert((n + 1) \in 0..2, "n would leave its type")
    /\ Len(box[1]) < 1
    /\ n' = n + 1
    /\ box' = [box EXCEPT ![1] = Append(box[1], [type |-> "Noise"])]

Hums ==
    /\ n = 1
    /\ Len(box[1]) < 1
    /\ n' = 2
    /\ box' = [box EXCEPT ![1] = Append(box[1], [type |-> "Hum", n |-> 1])]

On_Ping(self) ==
    /\ box[self] # <<>>
    /\ LET msg == Head(box[self])
       IN  /\ msg.type = "Ping"
           /\ n' = 0
           /\ box' = [box EXCEPT ![self] = Tail(box[self])]

Ignore(self) ==
    /\ box[self] # <<>>
    /\ LET msg == Head(box[self])
       IN  /\ (msg.type = "Noise" \/ msg.type = "Hum")
           /\ box' = [box EXCEPT ![self] = Tail(box[self])]
           /\ UNCHANGED n

Next ==
    \/ Env
    \/ Hums
    \/ \E self \in P: On_Ping(self)
    \/ \E self \in P: Ignore(self)

\* The run may stop here, so this is no deadlock.
Ended == n = 2
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* a
\* Possible if TLC finds this violated.
a == TypeOK => ~(n = 2)
===============================================================

---- ignore_one_copy.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- ignore_one_copy_a.cfg: a
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a
