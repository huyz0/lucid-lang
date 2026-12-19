---- MODULE CoffeeCan ----
\* Mirror of crates/lucid-core/tests/scenarios/coffee_can.lucid.
EXTENDS Naturals
VARIABLES black, white
vars == <<black, white>>
Max == 6
Init == black \in 0..Max /\ white \in 0..Max /\ 1 <= black + white /\ black + white <= Max
TwoBlack == black >= 2 /\ black' = black - 1 /\ UNCHANGED white
TwoWhite == white >= 2 /\ white' = white - 2 /\ black' = black + 1
Mixed == black >= 1 /\ white >= 1 /\ black' = black - 1 /\ UNCHANGED white
Next == TwoBlack \/ TwoWhite \/ Mixed
Spec == Init /\ [][Next]_vars /\ WF_vars(TwoBlack) /\ WF_vars(TwoWhite) /\ WF_vars(Mixed)
Empties == <>(black + white = 1)
====
