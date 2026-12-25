-------------------- MODULE mixed_5194 --------------------
\* Random 5194
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
RECURSIVE Closure(_)
Closure(set) ==
    CHOOSE C \in {
        IF p[2] \subseteq p[1] THEN p[1] ELSE Closure(p[1] \cup p[2]):
            p \in {
                <<R, {<<q[1][1], q[2][2]>>: q \in {q \in R \X R: q[1][2] = q[2][1]}}>>:
                    R \in {set}}}: TRUE
Actor1 == {"red", "green"}
Actor2 == {1}

VARIABLES v5, v6, pc, w7, net8
vars == <<v5, v6, pc, w7, net8>>

TypeOK ==
    /\ v5 \in [BOOLEAN -> {1}]
    /\ v6 \in BOOLEAN
    /\ w7 \in [Actor2 -> {"red", "green"}]
    /\ Len(net8) <= 1 /\ net8 \in Seq([type: {"Ping"}] \cup [type: {"Data"}, f4: BOOLEAN] \cup [type: {"Stop"}])

Init ==
    /\ v5 = (FALSE :> 1) @@ (TRUE :> 1)
    /\ v6 = TRUE
    /\ pc = [self \in Actor1 |-> "start"]
    /\ w7 = [self \in Actor2 |-> "red"]
    /\ net8 = <<>>

Act9 ==
    /\ v6 /\ 1 > 1
    /\ Assert(0 # 0 /\ 2 # 0, "checked")
    /\ Assert(0 # 1 /\ 2 # 1, "checked")
    /\ Assert(0 # 2 /\ 2 # 2, "checked")
    /\ UNCHANGED <<v5, v6, pc, w7, net8>>

Act11 ==
    /\ \E q12 \in Actor1:
         /\ (q12 # q12 => Len(net8) < 1)
         /\ v6' = (IF TRUE \in DOMAIN v5 THEN TRUE ELSE IF FALSE \in DOMAIN v5 THEN FALSE ELSE v6)
         /\ net8' = (IF q12 # q12 THEN Append(net8, [type |-> "Stop"]) ELSE net8)
         /\ UNCHANGED <<v5, pc, w7>>

Act14 ==
    /\ 1 \notin {1}
    /\ (Assert(v6 \/ <<"green", "green">> \in Closure({<<w7[1], "green">>, <<"red", "red">>}), "checked")) = TRUE
    /\ v5' = [v5 EXCEPT ![v6] = 1]
    /\ UNCHANGED <<v6, pc, w7, net8>>

Actor1_start(self) ==
    /\ pc[self] = "start"
    /\ v5' = [v5 EXCEPT ![<<"green", self>> \in Closure({<<"green", "green">>, <<"green", self>>})] = 1]
    /\ pc' = [pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED <<v6, w7, net8>>

Actor1_process(self) ==
    \/ Actor1_start(self)

Act16(self) ==
    /\ LET new_v5 == IF 1 - self > self THEN [k17 \in {TRUE, FALSE} |-> 1] ELSE [v5 EXCEPT ![v6] = IF v6 THEN 1 ELSE self]
       IN  /\ v5' = new_v5
           /\ w7' = [w7 EXCEPT ![self] = "green"]
           /\ UNCHANGED <<v6, pc, net8>>

Lose ==
    /\ \E i \in DOMAIN net8:
         /\ (i > 1 => net8[i - 1] # net8[i])
         /\ net8' = SubSeq(net8, 1, i - 1) \o SubSeq(net8, i + 1, Len(net8))
         /\ UNCHANGED <<v5, v6, pc, w7>>

Next ==
    \/ Act9
    \/ Act11
    \/ Act14
    \/ \E self \in Actor1: Actor1_process(self)
    \/ \E self \in Actor2: Act16(self)
    \/ Lose

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Actor1: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* rule 1
rule_1 == ~(Sum([x18 \in 0..1 |-> x18]) >= Quot(-1, -2))

\* rule 2
rule_2 == ~(\E x19 \in {"red", "green"}: pc["green"] = "start")
==========================================================

---- mixed_5194.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT rule_1
INVARIANT rule_2
