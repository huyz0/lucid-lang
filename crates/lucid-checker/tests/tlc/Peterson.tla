---- MODULE Peterson ----
\* Mirror of crates/lucid-core/tests/scenarios/peterson.lucid.
EXTENDS Naturals
VARIABLES flag, turn, in_critical, pc
vars == <<flag, turn, in_critical, pc>>
P == {1, 2}
Other(p) == 3 - p
Init == flag = [i \in P |-> FALSE] /\ turn = 1 /\ in_critical = 0 /\ pc = [p \in P |-> "start"]
Raise(p) == pc[p] = "start" /\ flag' = [flag EXCEPT ![p] = TRUE]
            /\ pc' = [pc EXCEPT ![p] = "set_turn"] /\ UNCHANGED <<turn, in_critical>>
SetTurn(p) == pc[p] = "set_turn" /\ turn' = Other(p)
              /\ pc' = [pc EXCEPT ![p] = "wait"] /\ UNCHANGED <<flag, in_critical>>
Wait(p) == pc[p] = "wait" /\ (~flag[Other(p)] \/ turn = p) /\ in_critical' = in_critical + 1
           /\ pc' = [pc EXCEPT ![p] = "critical"] /\ UNCHANGED <<flag, turn>>
Critical(p) == pc[p] = "critical" /\ in_critical' = in_critical - 1
               /\ pc' = [pc EXCEPT ![p] = "leave"] /\ UNCHANGED <<flag, turn>>
Lower(p) == pc[p] = "leave" /\ flag' = [flag EXCEPT ![p] = FALSE]
            /\ pc' = [pc EXCEPT ![p] = "start"] /\ UNCHANGED <<turn, in_critical>>
Proc(p) == Raise(p) \/ SetTurn(p) \/ Wait(p) \/ Critical(p) \/ Lower(p)
Next == \E p \in P : Proc(p)
Spec == Init /\ [][Next]_vars /\ \A p \in P : WF_vars(Proc(p))
Mutex == in_critical <= 1
NoStarvation == \A p \in P : (pc[p] = "wait") ~> (pc[p] = "critical")
====
