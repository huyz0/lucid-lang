-------------------- MODULE loop_messages --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES s, n
vars == <<s, n>>

TypeOK ==
    /\ s \in SUBSET ([type: {"Go"}, n: 0..1] \cup [type: {"Halt"}])
    /\ n \in 0..3

Init ==
    /\ s = {[type |-> "Halt"]}
    /\ n = 0

T ==
    /\ \E p \in {[type |-> "Go", n |-> 0], [type |-> "Go", n |-> 1]}:
         /\ LET test == [type |-> "Go", n |-> 0] \in s \cup {p}
                test_1 == [type |-> "Go", n |-> 0].type = "Go"
                new_n == ((IF [type |-> "Halt"] \in s \cup {p} THEN IF [type |-> "Halt"].type = "Go" THEN (n + [type |-> "Halt"].n) % 4 ELSE IF [type |-> "Halt"].type = "Halt" THEN 0 ELSE n ELSE n) + [type |-> "Go", n |-> 0].n) % 4
                test_2 == [type |-> "Go", n |-> 0].type = "Halt"
                new_n_1 == IF test THEN IF test_1 THEN new_n ELSE IF test_2 THEN 0 ELSE IF [type |-> "Halt"] \in s \cup {p} THEN IF [type |-> "Halt"].type = "Go" THEN (n + [type |-> "Halt"].n) % 4 ELSE IF [type |-> "Halt"].type = "Halt" THEN 0 ELSE n ELSE n ELSE IF [type |-> "Halt"] \in s \cup {p} THEN IF [type |-> "Halt"].type = "Go" THEN (n + [type |-> "Halt"].n) % 4 ELSE IF [type |-> "Halt"].type = "Halt" THEN 0 ELSE n ELSE n
                new_n_2 == IF test THEN IF test_1 THEN new_n ELSE IF test_2 THEN 0 ELSE IF [type |-> "Halt"] \in s \cup {p} THEN IF [type |-> "Halt"].type = "Go" THEN (n + [type |-> "Halt"].n) % 4 ELSE IF [type |-> "Halt"].type = "Halt" THEN 0 ELSE n ELSE n ELSE IF [type |-> "Halt"] \in s \cup {p} THEN IF [type |-> "Halt"].type = "Go" THEN (n + [type |-> "Halt"].n) % 4 ELSE IF [type |-> "Halt"].type = "Halt" THEN 0 ELSE n ELSE n
                test_3 == [type |-> "Go", n |-> 1] \in s \cup {p}
                test_4 == [type |-> "Go", n |-> 1].type = "Go"
                test_5 == [type |-> "Go", n |-> 1].type = "Halt"
                test_6 == [type |-> "Halt"] # [type |-> "Halt"]
            IN  /\ \E new_n_3 \in {IF [type |-> "Halt"] \in s \cup {p} THEN IF test_6 THEN [type |-> "Halt"].n ELSE IF test_3 THEN IF test_4 THEN (new_n_2 + [type |-> "Go", n |-> 1].n) % 4 ELSE IF test_5 THEN 0 ELSE new_n_2 ELSE new_n_2 ELSE IF test_3 THEN IF test_4 THEN (new_n_2 + [type |-> "Go", n |-> 1].n) % 4 ELSE IF test_5 THEN 0 ELSE new_n_2 ELSE new_n_2}:
                     /\ \E new_n_4 \in {IF [type |-> "Halt"] \in s \cup {p} THEN IF test_6 THEN [type |-> "Halt"].n ELSE IF test_3 THEN IF test_4 THEN (new_n_2 + [type |-> "Go", n |-> 1].n) % 4 ELSE IF test_5 THEN 0 ELSE new_n_2 ELSE new_n_2 ELSE IF test_3 THEN IF test_4 THEN (new_n_2 + [type |-> "Go", n |-> 1].n) % 4 ELSE IF test_5 THEN 0 ELSE new_n_2 ELSE new_n_2}:
                          /\ LET test_7 == [type |-> "Go", n |-> 0] \in s \cup {p}
                                 test_8 == [type |-> "Go", n |-> 0] # [type |-> "Halt"]
                                 test_9 == [type |-> "Go", n |-> 1] \in s \cup {p}
                                 test_10 == [type |-> "Go", n |-> 1] # [type |-> "Halt"]
                             IN  /\ s' = s \cup {p}
                                 /\ n' = (IF test_9 THEN IF test_10 THEN [type |-> "Go", n |-> 1].n ELSE IF test_7 THEN IF test_8 THEN [type |-> "Go", n |-> 0].n ELSE new_n_4 ELSE new_n_4 ELSE IF test_7 THEN IF test_8 THEN [type |-> "Go", n |-> 0].n ELSE new_n_4 ELSE new_n_4)

Next ==
    \/ T

Spec == Init /\ [][Next]_vars

\* p
\* Possible if TLC finds this violated.
p_2 == TypeOK => ~(n = 1)
=============================================================

---- loop_messages.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- loop_messages_p_2.cfg: p
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT p_2
