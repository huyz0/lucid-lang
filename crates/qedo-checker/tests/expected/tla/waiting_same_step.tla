-------------------- MODULE waiting_same_step --------------------
\* Waiting in the same step
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Box == 1..2
Helper == 1..2

VARIABLES filled, Two_pc, All_pc, Get_pc, Old_pc, Helper_pc, alive, net, mail, inbox, old
vars == <<filled, Two_pc, All_pc, Get_pc, Old_pc, Helper_pc, alive, net, mail, inbox, old>>

TypeOK ==
    /\ filled \in BOOLEAN
    /\ alive \in [Helper -> BOOLEAN]
    /\ Len(net) <= 1 /\ net \in Seq({"A", "B"})
    /\ \A c \in Box: Len(mail[c]) <= 1 /\ mail[c] \in Seq({"A", "B"})
    /\ Len(inbox) <= 1 /\ inbox \in Seq({"A", "B"})
    /\ \A c \in Box: Len(old[c]) <= 1 /\ old[c] \in Seq({"A", "B"})

Init ==
    /\ filled = FALSE
    /\ Two_pc = "start"
    /\ All_pc = "start"
    /\ Get_pc = "start"
    /\ Old_pc = "start"
    /\ Helper_pc = [self \in Helper |-> "start"]
    /\ alive = [self \in Helper |-> FALSE]
    /\ net = <<>>
    /\ mail = [self \in Box |-> <<>>]
    /\ inbox = <<>>
    /\ old = [self \in Box |-> <<>>]

Fill ==
    /\ ~filled
    /\ Len(inbox) < 1
    /\ Len(old[2]) < 1
    /\ filled' = TRUE
    /\ inbox' = Append(inbox, "A")
    /\ old' = [old EXCEPT ![2] = Append(old[2], "B")]
    /\ UNCHANGED <<Two_pc, All_pc, Get_pc, Old_pc, Helper_pc, alive, net, mail>>

Three ==
    /\ \E n \in {1}:
         /\ (\E c \in Helper: ~alive[c]) = TRUE
         /\ LET new == Min({c \in Helper: ~alive[c]})
            IN  /\ (\E c \in Helper: ~[alive EXCEPT ![new] = TRUE][c]) = TRUE
                /\ \E new_1 \in {Min({c \in Helper: ~[alive EXCEPT ![new] = TRUE][c]})}:
                     /\ (\E c \in Helper: ~[alive EXCEPT ![new] = TRUE, ![new_1] = TRUE][c]) = TRUE
                     /\ \E new_2 \in {Min({c \in Helper: ~[alive EXCEPT ![new] = TRUE, ![new_1] = TRUE][c]})}:
                          /\ alive' = [alive EXCEPT ![new] = TRUE, ![new_1] = TRUE, ![new_2] = TRUE]
                          /\ UNCHANGED <<filled, Two_pc, All_pc, Get_pc, Old_pc, Helper_pc, net, mail, inbox, old>>

Choice ==
    /\ \E n \in {1, 2}:
         /\ (n = 1 => Len(net) < 1)
         /\ (n = 1 => Len(Append(net, "A")) < 1)
         /\ (~(n = 1) => ~filled)
         /\ filled' = (IF n = 1 THEN filled ELSE TRUE)
         /\ net' = (IF n = 1 THEN Append(Append(net, "A"), "B") ELSE net)
         /\ UNCHANGED <<Two_pc, All_pc, Get_pc, Old_pc, Helper_pc, alive, mail, inbox, old>>

Two_start ==
    /\ Two_pc = "start"
    /\ Len(net) < 1
    /\ Len(Append(net, "A")) < 1
    /\ Two_pc' = "Done"
    /\ net' = Append(Append(net, "A"), "B")
    /\ UNCHANGED <<filled, All_pc, Get_pc, Old_pc, Helper_pc, alive, mail, inbox, old>>

Two_process ==
    \/ Two_start

All_start ==
    /\ All_pc = "start"
    /\ (\A q \in Box: Len(mail[q]) < 1)
    /\ LET new_mail == [q_1 \in Box |-> Append([q \in Box |-> Append(mail[q], "A")][q_1], "B")]
       IN  /\ (\A q_1 \in Box: Len([q \in Box |-> Append(mail[q], "A")][q_1]) < 1)
           /\ All_pc' = "Done"
           /\ mail' = new_mail
           /\ UNCHANGED <<filled, Two_pc, Get_pc, Old_pc, Helper_pc, alive, net, inbox, old>>

All_process ==
    \/ All_start

Get_start ==
    /\ Get_pc = "start"
    /\ inbox # <<>>
    /\ LET msg == Head(inbox)
       IN  /\ msg = "A"
           /\ Tail(inbox) # <<>>
           /\ LET msg_1 == Head(Tail(inbox))
              IN  /\ msg_1 = "B"
                  /\ Get_pc' = "Done"
                  /\ inbox' = Tail(Tail(inbox))
                  /\ UNCHANGED <<filled, Two_pc, All_pc, Old_pc, Helper_pc, alive, net, mail, old>>

Get_process ==
    \/ Get_start

Old_start ==
    /\ Old_pc = "start"
    /\ filled
    /\ Len(old[1]) < 1
    /\ (\A q \in Box: Len([old EXCEPT ![1] = Append(old[1], "A")][q]) < 1)
    /\ Old_pc' = "Done"
    /\ old' = [q \in Box |-> Append([old EXCEPT ![1] = Append(old[1], "A")][q], "B")]
    /\ UNCHANGED <<filled, Two_pc, All_pc, Get_pc, Helper_pc, alive, net, mail, inbox>>

Old_process ==
    \/ Old_start

Helper_start(self) ==
    /\ alive[self]
    /\ Helper_pc[self] = "start"
    /\ filled /\ ~filled
    /\ Helper_pc' = [Helper_pc EXCEPT ![self] = "start"]
    /\ alive' = [alive EXCEPT ![self] = FALSE]
    /\ UNCHANGED <<filled, Two_pc, All_pc, Get_pc, Old_pc, net, mail, inbox, old>>

Helper_process(self) ==
    \/ Helper_start(self)

Next ==
    \/ Fill
    \/ Three
    \/ Choice
    \/ Two_process
    \/ All_process
    \/ Get_process
    \/ Old_process
    \/ \E self \in Helper: Helper_process(self)

\* The run may stop here, so this is no deadlock.
Ended == Two_pc = "Done" /\ All_pc = "Done" /\ Get_pc = "Done" /\ Old_pc = "Done" /\ (\A c \in Helper: ~alive[c])
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
=================================================================

---- waiting_same_step.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
