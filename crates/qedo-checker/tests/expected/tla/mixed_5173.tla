-------------------- MODULE mixed_5173 --------------------
\* Random 5173
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

NameOrder == <<"red", "green">>
Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
\* The members of a set as a sequence.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE
RECURSIVE Closure(_)
Closure(set) ==
    CHOOSE C \in {
        IF p[2] \subseteq p[1] THEN p[1] ELSE Closure(p[1] \cup p[2]):
            p \in {
                <<R, {<<q[1][1], q[2][2]>>: q \in {q \in R \X R: q[1][2] = q[2][1]}}>>:
                    R \in {set}}}: TRUE

VARIABLES v6, v7, v8, v9, w10, pc, net11, last, matched
vars == <<v6, v7, v8, v9, w10, pc, net11, last, matched>>

TypeOK ==
    /\ Len(v6) <= 2 /\ v6 \in Seq(0..1)
    /\ v7 \in [{"red", "green"} -> 1..3]
    /\ v8 \in {"red", "green"}
    /\ v9 \in BOOLEAN \cup {none}
    /\ w10 \in 1..2
    /\ Len(net11) <= 1 /\ net11 \in Seq([type: {"Ping"}] \cup [type: {"Data"}, f4: BOOLEAN, f5: {"red", "green"}])

Init ==
    /\ v6 = <<0>>
    /\ v7 = ("green" :> 3) @@ ("red" :> 2)
    /\ v8 = "green"
    /\ v9 = none
    /\ w10 = 2
    /\ pc = "start"
    /\ net11 = <<>>
    /\ last = [events |-> <<>>]
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "s15" /\ e.actor = "Actor2" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ pc' = "Done" THEN {2} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "s15" /\ e.actor = "Actor2" /\ e.id = 1 THEN {} ELSE matched \cap {1})

On_Data ==
    /\ net11 # <<>>
    /\ LET msg == Head(net11)
       IN  /\ msg.type = "Data"
           /\ v6' = (IF Len(v6) < 2 THEN Append(v6, 2 % 2) ELSE v6)
           /\ net11' = Tail(net11)
           /\ UNCHANGED <<v7, v8, v9, w10, pc>>
           /\ Record(<<[kind |-> "receive", actor |-> "Actor1", id |-> 1, channel |-> "net11", msg |-> msg]>>, FALSE)

Actor2_start ==
    /\ pc = "start"
    /\ (v7[v8] >= 1 \/ 3 = w10) = TRUE
    /\ (~(w10 >= w10 /\ v7[v8] > w10) => Assert(\E x14 \in 1..2: w10 = x14, "checked")) = TRUE
    /\ v6' = (IF w10 >= w10 /\ v7[v8] > w10 THEN <<0>> ELSE v6)
    /\ pc' = "s15"
    /\ UNCHANGED <<v7, v8, v9, w10, net11>>
    /\ Record(<<[kind |-> "step", actor |-> "Actor2", id |-> 1, name |-> "start"]>>, FALSE)

Actor2_s15 ==
    /\ pc = "s15"
    /\ net11 # <<>>
    /\ LET msg == Head(net11)
       IN  /\ \E p17 \in 0..1:
                /\ v9' = (IF v9 # none THEN v9 ELSE FALSE)
                /\ pc' = "start"
                /\ net11' = Tail(net11)
                /\ UNCHANGED <<v6, v7, v8, w10>>
                /\ Record(<<[kind |-> "step", actor |-> "Actor2", id |-> 1, name |-> "s15"], [kind |-> "receive", actor |-> "Actor2", id |-> 1, channel |-> "net11", msg |-> msg]>>, FALSE)

Actor2_process ==
    \/ Actor2_start
    \/ Actor2_s15

Act18 ==
    /\ LET new_v6 == IF Len(IF Len(v6) < 2 THEN Append(v6, Min({Max({w10, 0}), 1})) ELSE v6) < 2 THEN Append(IF Len(v6) < 2 THEN Append(v6, Min({Max({w10, 0}), 1})) ELSE v6, Min({Max({w10, 0}), 1})) ELSE IF Len(v6) < 2 THEN Append(v6, Min({Max({w10, 0}), 1})) ELSE v6
       IN  /\ Assert(Len((IF Len(v6) < 2 THEN Append(v6, Min({Max({w10, 0}), 1})) ELSE v6)) <= 2 /\ (IF Len(v6) < 2 THEN Append(v6, Min({Max({w10, 0}), 1})) ELSE v6) \in Seq(0..1), "v6 would leave its type")
           /\ LET test == \E x20 \in {"red", "green"}: 0 # w10
              IN  /\ v6' = new_v6
                  /\ w10' = (IF test THEN IF 2 \notin {0, 2} THEN Min({Max({2, 1}), 2}) ELSE w10 ELSE w10)
                  /\ UNCHANGED <<v7, v8, v9, pc, net11>>
                  /\ Record(<<[kind |-> "step", actor |-> "Actor2", id |-> 1, name |-> "Act18"]>>, FALSE)

Duplicate ==
    /\ Len(net11) < 1
    /\ \E i \in DOMAIN net11:
         /\ (i > 1 => net11[i - 1] # net11[i])
         /\ net11' = SubSeq(net11, 1, i) \o SubSeq(net11, i, Len(net11))
         /\ UNCHANGED <<v6, v7, v8, v9, w10, pc>>
         /\ Record(<<>>, FALSE)

Next ==
    \/ On_Data
    \/ Actor2_process
    \/ Act18
    \/ Duplicate

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* rule 1
rule_1 == (\E x23 \in {"red", "green"}: v9 = none) => (\E x24 \in Elems(LET ks == Sorted(DOMAIN v7, LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN ks |-> v7[ks[i]]]): <<v8, v8>> \in Closure({<<"red", v8>>, <<v8, "red">>}))

\* rule 2
rule_2 == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "s15" /\ e.actor = "Actor2" /\ e.id = 1) => pc = "Done"

\* rule 3
rule_3 == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "s15" /\ e.actor = "Actor2" /\ e.id = 1) => (\E x25 \in {TRUE, FALSE}: pc = "s15")

\* scenario: a run
\* Possible if TLC finds this violated.
scenario_a_run == TypeOK => 2 \notin matched
==========================================================

---- mixed_5173.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT rule_1
INVARIANT rule_2
INVARIANT rule_3

---- mixed_5173_scenario_a_run.cfg: scenario: a run
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_a_run
