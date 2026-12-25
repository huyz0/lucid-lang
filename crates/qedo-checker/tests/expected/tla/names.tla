-------------------- MODULE names --------------------
\* Names
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

NameOrder == <<"pale", "dark">>
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
\* The members of a set as a sequence. TLC may compute an argument again
\* wherever its name is used, but not what a bound name stands for.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE

VARIABLES Init_2, xWF_x, LET_, self_2, mood, x_1, steps, flags, Vars_Init, pc, Vars_pc
vars == <<Init_2, xWF_x, LET_, self_2, mood, x_1, steps, flags, Vars_Init, pc, Vars_pc>>

TypeOK ==
    /\ Init_2 \in 0..2
    /\ xWF_x \in BOOLEAN
    /\ LET_ \in {"pale", "dark"}
    /\ self_2 \in [type: {"Paint"}, value: {"pale", "dark"}] \cup [type: {"Count"}, value: 0..2] \cup [type: {"Both"}, value: {"pale", "dark"}, size: 0..1] \cup [type: {"Quiet"}]
    /\ mood \in [type: {"Good"}, why: {"pale", "dark"}] \cup [type: {"Bad"}, why: {"pale", "dark"}]
    /\ x_1 \in 0..1
    /\ steps \in [BOOLEAN -> {"pale", "dark"}]
    /\ flags \in [{"pale", "dark"} -> SUBSET BOOLEAN]
    /\ Vars_Init \in 0..1
    /\ pc \in 0..1

Init ==
    /\ Init_2 = 0
    /\ xWF_x = FALSE
    /\ LET_ = "pale"
    /\ self_2 = [type |-> "Quiet"]
    /\ mood = [type |-> "Good", why |-> "pale"]
    /\ x_1 = 0
    /\ steps = (FALSE :> "dark") @@ (TRUE :> "pale")
    /\ flags = ("dark" :> {TRUE}) @@ ("pale" :> {})
    /\ Vars_Init = 0
    /\ pc = 0
    /\ Vars_pc = "start"

CHOOSE_ ==
    /\ Init_2 < 2
    /\ Init_2' = Init_2 + 1
    /\ self_2' = [type |-> "Count", value |-> Init_2 + 1]
    /\ UNCHANGED <<xWF_x, LET_, mood, x_1, steps, flags, Vars_Init, pc, Vars_pc>>

Spec_2 ==
    /\ LET_' = (IF LET_ = "pale" THEN "dark" ELSE "pale")
    /\ self_2' = [type |-> "Paint", value |-> IF LET_ = "pale" THEN "dark" ELSE "pale"]
    /\ mood' = [type |-> "Bad", why |-> IF LET_ = "pale" THEN "dark" ELSE "pale"]
    /\ steps' = [steps EXCEPT ![xWF_x] = IF LET_ = "pale" THEN "dark" ELSE "pale"]
    /\ flags' = [flags EXCEPT ![IF LET_ = "pale" THEN "dark" ELSE "pale"] = flags[IF LET_ = "pale" THEN "dark" ELSE "pale"] \cup {xWF_x}]
    /\ UNCHANGED <<Init_2, xWF_x, x_1, Vars_Init, pc, Vars_pc>>

Next_2 ==
    /\ xWF_x' = (IF self_2.type = "Paint" THEN self_2.value = "dark" ELSE xWF_x)
    /\ self_2' = (IF self_2.type = "Paint" THEN [type |-> "Both", value |-> self_2.value, size |-> x_1] ELSE IF self_2.type = "Both" THEN [type |-> "Quiet"] ELSE self_2)
    /\ mood' = (IF self_2.type = "Paint" THEN mood ELSE IF self_2.type = "Both" THEN mood ELSE IF self_2.type = "Count" THEN mood ELSE IF TRUE THEN [type |-> "Good", why |-> "dark"] ELSE mood)
    /\ x_1' = (IF self_2.type = "Paint" THEN x_1 ELSE IF self_2.type = "Both" THEN 1 - self_2.size ELSE IF self_2.type = "Count" THEN self_2.value % 2 ELSE x_1)
    /\ UNCHANGED <<Init_2, LET_, steps, flags, Vars_Init, pc, Vars_pc>>

Vars_start ==
    /\ Vars_pc = "start"
    /\ self_2 = [type |-> "Quiet"]
    /\ Vars_Init' = 1 - Vars_Init
    /\ Vars_pc' = "CHOOSE"
    /\ UNCHANGED <<Init_2, xWF_x, LET_, self_2, mood, x_1, steps, flags, pc>>

Vars_CHOOSE ==
    /\ Vars_pc = "CHOOSE"
    /\ pc' = Vars_Init
    /\ Vars_pc' = "start"
    /\ UNCHANGED <<Init_2, xWF_x, LET_, self_2, mood, x_1, steps, flags, Vars_Init>>

Vars_process ==
    \/ Vars_start
    \/ Vars_CHOOSE

Next ==
    \/ CHOOSE_
    \/ Spec_2
    \/ Next_2
    \/ Vars_process

\* The run may stop here, so this is no deadlock.
Ended == Vars_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* Init
Init_3 == Init_2 <= 2

\* 3 is too much
_3_is_too_much == ~(Init_2 = 3)

\* a message is painted
\* Possible if TLC finds this violated.
a_message_is_painted == TypeOK => ~(self_2 = [type |-> "Paint", value |-> "dark"])

\* moods differ
\* Possible if TLC finds this violated.
moods_differ == TypeOK => ~(mood = [type |-> "Bad", why |-> "dark"])

\* all flags
\* Possible if TLC finds this violated.
all_flags == TypeOK => ~(\E s \in {"pale", "dark"}: flags[s] = {TRUE, FALSE})

\* names have an order
names_have_an_order == Sorted({"pale", "dark"}, LAMBDA a, b: Before(a, b))[1] = "pale" /\ Sorted({"pale", "dark"}, LAMBDA a, b: Before(b, a))[1] # Sorted({"pale", "dark"}, LAMBDA a, b: Before(a, b))[1]

\* values in order
values_in_order == (LET ks == Sorted(DOMAIN steps, LAMBDA a, b: ~a /\ b) IN [i \in DOMAIN ks |-> steps[ks[i]]]) # <<"pale">> /\ Len(LET ks == Sorted(DOMAIN flags, LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN ks |-> flags[ks[i]]]) = 2

\* a set is no map
a_set_is_no_map == ~({LET_} = {} /\ DOMAIN steps = {}) /\ ~({LET_} = {} /\ DOMAIN steps = {})
=====================================================

---- names.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT Init_3
INVARIANT _3_is_too_much
INVARIANT names_have_an_order
INVARIANT values_in_order
INVARIANT a_set_is_no_map

---- names_a_message_is_painted.cfg: a message is painted
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_message_is_painted

---- names_moods_differ.cfg: moods differ
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT moods_differ

---- names_all_flags.cfg: all flags
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT all_flags
