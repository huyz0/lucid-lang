-------------------- MODULE copies_from_names --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

P == 1..3

VARIABLES t, q, at, x, next, l, pc, net
vars == <<t, q, at, x, next, l, pc, net>>

TypeOK ==
    /\ t \in P \X P
    /\ Len(q) <= 1 /\ q \in Seq([type: {"Idle"}] \cup [type: {"From"}, from: P, n: 0..1])
    /\ at \in [0..1 -> [left: P, right: P \cup {none}]]
    /\ x \in [P -> 0..9]
    /\ next \in [P -> P]
    /\ \A c \in P: Len(l[c]) <= 1 /\ l[c] \in Seq(P)
    /\ Len(net) <= 1 /\ net \in Seq([type: {"Idle"}] \cup [type: {"From"}, from: P, n: 0..1])

Init ==
    /\ t = <<1, 3>>
    /\ q = <<>>
    /\ at = (1 :> [left |-> 3, right |-> 1]) @@ (0 :> [left |-> 1, right |-> none])
    /\ x = [self \in P |-> 0]
    /\ next = [self \in P |-> 2]
    /\ l = [self \in P |-> <<2>>]
    /\ pc = "start"
    /\ net = <<>>

Let ==
    /\ x[2] = 2
    /\ x' = [x EXCEPT ![next[1]] = 3]
    /\ UNCHANGED <<t, q, at, next, l, pc, net>>

Pick ==
    /\ \E a \in P:
         /\ x[2] = 3 /\ a # 2
         /\ x' = [x EXCEPT ![next[a]] = 4]
         /\ UNCHANGED <<t, q, at, next, l, pc, net>>

For ==
    /\ x[2] = 4
    /\ x' = [x EXCEPT ![next[1]] = 5, ![next[2]] = 5, ![next[3]] = 5]
    /\ UNCHANGED <<t, q, at, next, l, pc, net>>

Places ==
    /\ \E i \in 0..1:
         /\ x[2] = 5
         /\ x' = [x EXCEPT ![t[i + 1]] = 6, ![at[i].left] = 6]
         /\ UNCHANGED <<t, q, at, next, l, pc, net>>

Param ==
    /\ \E p \in P:
         /\ \E i \in {0, 1}:
              /\ x[3] = 6
              /\ x' = [x EXCEPT ![next[p]] = 7, ![next[t[i + 1]]] = 8]
              /\ UNCHANGED <<t, q, at, next, l, pc, net>>

Queue ==
    /\ x[2] = 8 /\ q = <<>>
    /\ Len(net) < 1
    /\ q' = <<[type |-> "From", from |-> 2, n |-> 0]>>
    /\ net' = Append(net, [type |-> "From", from |-> 1, n |-> 1])
    /\ UNCHANGED <<t, at, x, next, l, pc>>

Match ==
    /\ q # <<>>
    /\ Assert(1 \in DOMAIN q, "q has no such place")
    /\ q' = <<>>
    /\ x' = [(IF q[1].type = "From" THEN [x EXCEPT ![next[q[1].from]] = 9, ![q[1].from] = 9 - q[1].n] ELSE x) EXCEPT ![q[1].from] = 9]
    /\ UNCHANGED <<t, at, next, l, pc, net>>

Own(self) ==
    /\ x[self] = 0
    /\ Assert(1 \in DOMAIN l[self], "l has no such place")
    /\ x' = [x EXCEPT ![next[self]] = 1, ![l[self][1]] = 1, ![next[next[self]]] = 1]
    /\ UNCHANGED <<t, q, at, next, l, pc, net>>

Me(self) ==
    /\ x[self] = 1
    /\ LET j == [type |-> "From", from |-> self, n |-> 0]
       IN  /\ x' = [x EXCEPT ![j.from] = 2]
           /\ UNCHANGED <<t, q, at, next, l, pc, net>>

On_From ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg.type = "From"
           /\ LET pair == <<msg.from, 3>>
              IN  /\ x' = [x EXCEPT ![next[msg.from]] = 1, ![next[pair[1]]] = pair[2]]
                  /\ net' = Tail(net)
                  /\ UNCHANGED <<t, q, at, next, l, pc>>

S_start ==
    /\ pc = "start"
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ x' = [x EXCEPT ![next[msg.from]] = 0]
           /\ pc' = "Done"
           /\ net' = Tail(net)
           /\ UNCHANGED <<t, q, at, next, l>>

S_process ==
    \/ S_start

Next ==
    \/ Let
    \/ Pick
    \/ For
    \/ Places
    \/ Param
    \/ Queue
    \/ Match
    \/ \E self \in P: Own(self)
    \/ \E self \in P: Me(self)
    \/ On_From
    \/ S_process

Spec == Init /\ [][Next]_vars

\* step 1
\* Possible if TLC finds this violated.
step_1 == TypeOK => ~(x[2] = 1)

\* step 2
\* Possible if TLC finds this violated.
step_2 == TypeOK => ~(x[2] = 2)

\* step 3
\* Possible if TLC finds this violated.
step_3 == TypeOK => ~(x[2] = 3)

\* step 4
\* Possible if TLC finds this violated.
step_4 == TypeOK => ~(x[2] = 4)

\* step 5
\* Possible if TLC finds this violated.
step_5 == TypeOK => ~(x[2] = 5)

\* step 6
\* Possible if TLC finds this violated.
step_6 == TypeOK => ~(x[3] = 6)

\* step 8
\* Possible if TLC finds this violated.
step_8 == TypeOK => ~(x[2] = 8)

\* step 9
\* Possible if TLC finds this violated.
step_9 == TypeOK => ~(x[2] = 9)

\* receive
\* Possible if TLC finds this violated.
receive == TypeOK => ~(x[2] = 0 /\ q # <<>>)

\* handler
\* Possible if TLC finds this violated.
handler == TypeOK => ~(x[2] = 3 /\ q # <<>>)
=================================================================

---- copies_from_names.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- copies_from_names_step_1.cfg: step 1
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT step_1

---- copies_from_names_step_2.cfg: step 2
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT step_2

---- copies_from_names_step_3.cfg: step 3
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT step_3

---- copies_from_names_step_4.cfg: step 4
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT step_4

---- copies_from_names_step_5.cfg: step 5
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT step_5

---- copies_from_names_step_6.cfg: step 6
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT step_6

---- copies_from_names_step_8.cfg: step 8
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT step_8

---- copies_from_names_step_9.cfg: step 9
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT step_9

---- copies_from_names_receive.cfg: receive
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT receive

---- copies_from_names_handler.cfg: handler
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT handler
