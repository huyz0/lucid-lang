-------------------- MODULE waiting_many --------------------
\* Many
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q
W == 1..2

VARIABLES x, s, r, ready, W_pc, V_pc, U_pc, net, bag, inbox
vars == <<x, s, r, ready, W_pc, V_pc, U_pc, net, bag, inbox>>

TypeOK ==
    /\ x \in 0..3
    /\ s \in SUBSET (1..3)
    /\ r \in [a: 0..3, b: 0..3]
    /\ ready \in BOOLEAN
    /\ Len(net) <= 1 /\ net \in Seq([type: {"Ping"}] \cup [type: {"Pong"}, n: 0..3] \cup [type: {"Quit"}])
    /\ BagCardinality(bag) <= 2 /\ \A m \in DOMAIN bag: m \in [type: {"Ping"}] \cup [type: {"Pong"}, n: 0..3] \cup [type: {"Quit"}]
    /\ \A c \in W: Len(inbox[c]) <= 1 /\ inbox[c] \in Seq([type: {"Ping"}] \cup [type: {"Pong"}, n: 0..3] \cup [type: {"Quit"}])

Init ==
    /\ x = 0
    /\ s = {}
    /\ r = [a |-> 1, b |-> 2]
    /\ ready = FALSE
    /\ W_pc = [self \in W |-> "start"]
    /\ V_pc = "start"
    /\ U_pc = "start"
    /\ net = <<>>
    /\ bag = EmptyBag
    /\ inbox = [self \in W |-> <<>>]

Go ==
    /\ \E n \in 1..3:
         /\ n > 5 /\ x < 9
         /\ x' = n
         /\ UNCHANGED <<s, r, ready, W_pc, V_pc, U_pc, net, bag, inbox>>

One ==
    /\ (x = 2 \/ r.a = 2) = TRUE
    /\ x' = 0
    /\ UNCHANGED <<s, r, ready, W_pc, V_pc, U_pc, net, bag, inbox>>

Pk ==
    /\ \E v \in s:
         /\ x' = v
         /\ UNCHANGED <<s, r, ready, W_pc, V_pc, U_pc, net, bag, inbox>>

Two ==
    /\ \E n \in 1..3:
         /\ (n = 1 => x = 9)
         /\ (~(n = 1) => x = 8)
         /\ x' = n
         /\ UNCHANGED <<s, r, ready, W_pc, V_pc, U_pc, net, bag, inbox>>

Cnt ==
    /\ Cardinality({w \in W: W_pc[w] = "Done"}) = 7
    /\ x' = 1
    /\ UNCHANGED <<s, r, ready, W_pc, V_pc, U_pc, net, bag, inbox>>

On_Ping ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg.type = "Ping"
           /\ ready
           /\ x' = 1
           /\ net' = Tail(net)
           /\ UNCHANGED <<s, r, ready, W_pc, V_pc, U_pc, bag, inbox>>

On_Pong ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg.type = "Pong"
           /\ x' = msg.n
           /\ net' = Tail(net)
           /\ UNCHANGED <<s, r, ready, W_pc, V_pc, U_pc, bag, inbox>>

On_Quit ==
    /\ \E msg \in BagToSet(bag):
         /\ msg.type = "Quit"
         /\ x' = 1
         /\ bag' = bag (-) SetToBag({msg})
         /\ UNCHANGED <<s, r, ready, W_pc, V_pc, U_pc, net, inbox>>

W_start(self) ==
    /\ W_pc[self] = "start"
    /\ self = 1
    /\ Len(net) < 1
    /\ W_pc' = [W_pc EXCEPT ![self] = "b"]
    /\ net' = Append(net, [type |-> "Ping"])
    /\ UNCHANGED <<x, s, r, ready, V_pc, U_pc, bag, inbox>>

W_b(self) ==
    /\ W_pc[self] = "b"
    /\ BagCardinality(bag) < 2
    /\ W_pc' = [W_pc EXCEPT ![self] = "c"]
    /\ bag' = bag (+) SetToBag({[type |-> "Pong", n |-> 1]})
    /\ UNCHANGED <<x, s, r, ready, V_pc, U_pc, net, inbox>>

W_c(self) ==
    /\ W_pc[self] = "c"
    /\ Len(net) < 1
    /\ W_pc' = [W_pc EXCEPT ![self] = "d"]
    /\ net' = Append(net, [type |-> "Quit"])
    /\ UNCHANGED <<x, s, r, ready, V_pc, U_pc, bag, inbox>>

W_d(self) ==
    /\ W_pc[self] = "d"
    /\ x' = 1
    /\ W_pc' = [W_pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED <<s, r, ready, V_pc, U_pc, net, bag, inbox>>

W_process(self) ==
    \/ W_start(self)
    \/ W_b(self)
    \/ W_c(self)
    \/ W_d(self)

V_start ==
    /\ V_pc = "start"
    /\ W_pc[1] = "c"
    /\ V_pc' = "line 52"
    /\ UNCHANGED <<x, s, r, ready, W_pc, U_pc, net, bag, inbox>>

V_line_52 ==
    /\ V_pc = "line 52"
    /\ inbox[1] # <<>>
    /\ LET msg == Head(inbox[1])
       IN  /\ msg.type = "Ping"
           /\ x' = 2
           /\ V_pc' = "Done"
           /\ inbox' = [inbox EXCEPT ![1] = Tail(inbox[1])]
           /\ UNCHANGED <<s, r, ready, W_pc, U_pc, net, bag>>

V_process ==
    \/ V_start
    \/ V_line_52

U_start ==
    /\ U_pc = "start"
    /\ W_pc[1] = "Done" /\ ready /\ Quot(x, 0) = 1
    /\ x' = 2
    /\ U_pc' = "Done"
    /\ UNCHANGED <<s, r, ready, W_pc, V_pc, net, bag, inbox>>

U_process ==
    \/ U_start

Next ==
    \/ Go
    \/ One
    \/ Pk
    \/ Two
    \/ Cnt
    \/ On_Ping
    \/ On_Pong
    \/ On_Quit
    \/ \E self \in W: W_process(self)
    \/ V_process
    \/ U_process

\* The run may stop here, so this is no deadlock.
Ended == (\A c \in W: W_pc[c] = "Done") /\ V_pc = "Done" /\ U_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
============================================================

---- waiting_many.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
