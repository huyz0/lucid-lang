-------------------- MODULE two_phase_commit --------------------
\* Two-phase commit
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Manager == {"r1", "r2", "r3"}

VARIABLES state, prepared, decided, to_tm, to_rm
vars == <<state, prepared, decided, to_tm, to_rm>>

has_committed(r) == state[r] = "committed"
has_aborted(r) == state[r] = "aborted"

TypeOK ==
    /\ state \in [Manager -> {"working", "prepared", "committed", "aborted"}]
    /\ prepared \in SUBSET {"r1", "r2", "r3"}
    /\ decided \in BOOLEAN
    /\ BagCardinality(to_tm) <= 3 /\ \A m \in DOMAIN to_tm: m \in [type: {"Prepared"}, rm: {"r1", "r2", "r3"}] \cup [type: {"Abort"}, rm: {"r1", "r2", "r3"}]
    /\ \A c \in Manager: Len(to_rm[c]) <= 1 /\ to_rm[c] \in Seq({"DoCommit", "DoAbort"})

Init ==
    /\ state = [self \in Manager |-> "working"]
    /\ prepared = {}
    /\ decided = FALSE
    /\ to_tm = EmptyBag
    /\ to_rm = [self \in Manager |-> <<>>]

Prepare(self) ==
    /\ state[self] = "working"
    /\ BagCardinality(to_tm) < 3
    /\ state' = [state EXCEPT ![self] = "prepared"]
    /\ to_tm' = to_tm (+) SetToBag({[type |-> "Prepared", rm |-> self]})
    /\ UNCHANGED <<prepared, decided, to_rm>>

ChooseToAbort(self) ==
    /\ state[self] = "working"
    /\ BagCardinality(to_tm) < 3
    /\ state' = [state EXCEPT ![self] = "aborted"]
    /\ to_tm' = to_tm (+) SetToBag({[type |-> "Abort", rm |-> self]})
    /\ UNCHANGED <<prepared, decided, to_rm>>

On_DoCommit(self) ==
    /\ to_rm[self] # <<>>
    /\ LET msg == Head(to_rm[self])
       IN  /\ msg = "DoCommit"
           /\ state' = [state EXCEPT ![self] = "committed"]
           /\ to_rm' = [to_rm EXCEPT ![self] = Tail(to_rm[self])]
           /\ UNCHANGED <<prepared, decided, to_tm>>

On_DoAbort(self) ==
    /\ to_rm[self] # <<>>
    /\ LET msg == Head(to_rm[self])
       IN  /\ msg = "DoAbort"
           /\ state' = [state EXCEPT ![self] = "aborted"]
           /\ to_rm' = [to_rm EXCEPT ![self] = Tail(to_rm[self])]
           /\ UNCHANGED <<prepared, decided, to_tm>>

On_Prepared ==
    /\ \E msg \in BagToSet(to_tm):
         /\ msg.type = "Prepared"
         /\ LET test == prepared \cup {msg.rm} = {"r1", "r2", "r3"} /\ ~decided
            IN  /\ (test => (\A q \in Manager: Len(to_rm[q]) < 1))
                /\ prepared' = prepared \cup {msg.rm}
                /\ decided' = (IF test THEN TRUE ELSE decided)
                /\ to_tm' = to_tm (-) SetToBag({msg})
                /\ to_rm' = (IF test THEN [q \in Manager |-> Append(to_rm[q], "DoCommit")] ELSE to_rm)
                /\ UNCHANGED state

On_Abort ==
    /\ \E msg \in BagToSet(to_tm):
         /\ msg.type = "Abort"
         /\ (~decided => (\A q \in Manager: Len(to_rm[q]) < 1))
         /\ decided' = (IF ~decided THEN TRUE ELSE decided)
         /\ to_tm' = to_tm (-) SetToBag({msg})
         /\ to_rm' = (IF ~decided THEN [q \in Manager |-> Append(to_rm[q], "DoAbort")] ELSE to_rm)
         /\ UNCHANGED <<state, prepared>>

Next ==
    \/ \E self \in Manager: Prepare(self)
    \/ \E self \in Manager: ChooseToAbort(self)
    \/ \E self \in Manager: On_DoCommit(self)
    \/ \E self \in Manager: On_DoAbort(self)
    \/ On_Prepared
    \/ On_Abort

\* The run may stop here, so this is no deadlock.
Ended == \A x \in {"r1", "r2", "r3"}: state[x] \in {"committed", "aborted"}
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in Manager: WF_vars(Prepare(self) /\ ~ENABLED (Prepare(self) /\ UNCHANGED vars))
    /\ \A self \in Manager: WF_vars(ChooseToAbort(self) /\ ~ENABLED (ChooseToAbort(self) /\ UNCHANGED vars))
    /\ \A self \in Manager: WF_vars(On_DoCommit(self))
    /\ \A self \in Manager: WF_vars(On_DoAbort(self))
    /\ WF_vars(On_Prepared)
    /\ WF_vars(On_Abort)

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* consistent
consistent == ~((\E r \in {"r1", "r2", "r3"}: has_committed(r)) /\ (\E r \in {"r1", "r2", "r3"}: has_aborted(r)))

\* commit is possible
\* Possible if TLC finds this violated.
commit_is_possible == TypeOK => ~(\A r \in {"r1", "r2", "r3"}: has_committed(r))

\* everyone decides
everyone_decides == <>((\A r \in {"r1", "r2", "r3"}: state[r] # "working") = TRUE /\ vars = vars)
================================================================

---- two_phase_commit.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT consistent
PROPERTY everyone_decides

---- two_phase_commit_commit_is_possible.cfg: commit is possible
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT commit_is_possible
