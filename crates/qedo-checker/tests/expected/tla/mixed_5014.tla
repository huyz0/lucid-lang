-------------------- MODULE mixed_5014 --------------------
\* Random 5014
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Min(S) == CHOOSE m \in S: \A n \in S: m <= n
Max(S) == CHOOSE m \in S: \A n \in S: m >= n
\* The members of a set as a sequence. TLC may compute an argument again
\* wherever its name is used, but not what a bound name stands for.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE
Actor1 == 1..2

VARIABLES v5, v6, w7, pc, alive
vars == <<v5, v6, w7, pc, alive>>

def8 == IF w7[2] \/ 0 > -1 THEN "green" ELSE "red"

TypeOK ==
    /\ v5 \in (0..1) \cup {none}
    /\ v6 \in SUBSET BOOLEAN
    /\ w7 \in [Actor1 -> BOOLEAN]
    /\ alive \in [Actor1 -> BOOLEAN]

Init ==
    /\ v5 = none
    /\ v6 = {}
    /\ w7 = [self \in Actor1 |-> TRUE]
    /\ pc = [self \in Actor1 |-> "start"]
    /\ alive = [self \in Actor1 |-> FALSE]

Actor1_start(self) ==
    /\ alive[self]
    /\ pc[self] = "start"
    /\ self % 3 = self
    /\ w7' = [w7 EXCEPT ![self] = IF w7[self] /\ -1 > self THEN IF Cardinality(v6) > 0 THEN Sorted(v6, LAMBDA a, b: ~a /\ b)[1] ELSE TRUE ELSE w7[self]]
    /\ pc' = [pc EXCEPT ![self] = "s13"]
    /\ UNCHANGED <<v5, v6, alive>>

Actor1_s13(self) ==
    /\ alive[self]
    /\ pc[self] = "s13"
    /\ IF self <= 0 /\ -1 = self
       THEN /\ v5' = Min({Max({self, 0}), 1})
            /\ pc' = [pc EXCEPT ![self] = "s14"]
            /\ UNCHANGED <<v6, w7, alive>>
       ELSE /\ v5' = self % 2
            /\ w7' = [w7 EXCEPT ![self] = TRUE]
            /\ pc' = [pc EXCEPT ![self] = "start"]
            /\ alive' = [alive EXCEPT ![self] = FALSE]
            /\ UNCHANGED v6

Actor1_s14(self) ==
    /\ alive[self]
    /\ pc[self] = "s14"
    /\ v5' = self % 2
    /\ w7' = [w7 EXCEPT ![self] = TRUE]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ alive' = [alive EXCEPT ![self] = FALSE]
    /\ UNCHANGED v6

Actor1_process(self) ==
    \/ Actor1_start(self)
    \/ Actor1_s13(self)
    \/ Actor1_s14(self)

Act9(self) ==
    /\ alive[self]
    /\ (-1) + 3 > self
    /\ IF v5 = none
       THEN /\ v6' = {w7[1] \/ def8 # "red"}
            /\ w7' = [w7 EXCEPT ![self] = w7[1] \/ def8 # "red"]
            /\ UNCHANGED <<v5, pc, alive>>
       ELSE /\ IF \A x11 \in v6: w7[1]
               THEN /\ (\E c \in Actor1: ~alive[c]) = TRUE
                    /\ LET new == Min({c \in Actor1: ~alive[c]})
                           new_w7 == [w7 EXCEPT ![new] = w7[self]][1] \/ (IF [w7 EXCEPT ![new] = w7[self]][2] \/ 0 > -1 THEN "green" ELSE "red") # "red"
                       IN  /\ v6' = {new_w7}
                           /\ w7' = [w7 EXCEPT ![new] = w7[self], ![self] = new_w7]
                           /\ alive' = [alive EXCEPT ![new] = TRUE]
                           /\ UNCHANGED <<v5, pc>>
               ELSE /\ (\E c \in Actor1: ~alive[c]) = TRUE
                    /\ LET new == Min({c \in Actor1: ~alive[c]})
                           new_w7_1 == [w7 EXCEPT ![new] = w7[self]][1] \/ (IF [w7 EXCEPT ![new] = w7[self]][2] \/ 0 > -1 THEN "green" ELSE "red") # "red"
                       IN  /\ v6' = {new_w7_1}
                           /\ w7' = [w7 EXCEPT ![new] = w7[self], ![self] = new_w7_1]
                           /\ alive' = [alive EXCEPT ![new] = TRUE]
                           /\ UNCHANGED <<v5, pc>>

Next ==
    \/ \E self \in Actor1: Actor1_process(self)
    \/ \E self \in Actor1: Act9(self)

Spec == Init /\ [][Next]_vars

\* rule 1
rule_1 == ~(alive[2] /\ pc[2] = "start" /\ ((alive[1] /\ pc[1] = "s13") \/ (alive[2] /\ pc[2] = "s13")))

\* rule 2
rule_2 == v6 = {TRUE} \/ (alive[1] /\ pc[1] = "start") \/ v6 \ {TRUE} \in SUBSET v6 \/ (alive[1] /\ pc[1] = "start")
==========================================================

---- mixed_5014.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT rule_1
INVARIANT rule_2
