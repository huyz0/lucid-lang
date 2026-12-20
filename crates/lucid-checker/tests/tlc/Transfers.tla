---- MODULE Transfers ----
\* Mirror of the "Two transfers" model in design/lucid-spec-v0.md (section 7.1).
EXTENDS Naturals
VARIABLES alice, bob, a, b, pc
P == {1, 2}
Init == alice = 50 /\ bob = 50 /\ a = [p \in P |-> 0] /\ b = [p \in P |-> 0]
        /\ pc = [p \in P |-> "start"]
Start(p) == pc[p] = "start" /\ a' = [a EXCEPT ![p] = alice]
            /\ pc' = [pc EXCEPT ![p] = "read_bob"] /\ UNCHANGED <<alice, bob, b>>
ReadBob(p) == pc[p] = "read_bob" /\ b' = [b EXCEPT ![p] = bob]
              /\ pc' = [pc EXCEPT ![p] = "write"] /\ UNCHANGED <<alice, bob, a>>
Write(p) == pc[p] = "write" /\ alice' = a[p] - 10 /\ bob' = b[p] + 10
            /\ pc' = [pc EXCEPT ![p] = "done"] /\ UNCHANGED <<a, b>>
Next == \E p \in P : Start(p) \/ ReadBob(p) \/ Write(p)
Conserved == alice + bob = 100
====
