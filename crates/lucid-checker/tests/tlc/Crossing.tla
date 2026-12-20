---- MODULE Crossing ----
\* Mirror of the first model in design/lucid-spec-v0.md (section 2).
VARIABLES light, walking
Init == light = "red" /\ walking = FALSE
Go == light = "red" /\ light' = "green" /\ UNCHANGED walking
Slow == light = "green" /\ light' = "yellow" /\ UNCHANGED walking
Stop == light = "yellow" /\ light' = "red" /\ UNCHANGED walking
StartWalking == light = "red" /\ ~walking /\ walking' = TRUE /\ UNCHANGED light
FinishWalking == walking /\ walking' = FALSE /\ UNCHANGED light
Next == Go \/ Slow \/ Stop \/ StartWalking \/ FinishWalking
Safe == ~(light = "green" /\ walking)
====
