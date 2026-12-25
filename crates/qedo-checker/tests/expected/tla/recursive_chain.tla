-------------------- MODULE recursive_chain --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE

VARIABLES n
vars == <<n>>

RECURSIVE d23(_)
RECURSIVE d22(_)
RECURSIVE d21(_)
RECURSIVE d20(_)
RECURSIVE d19(_)
RECURSIVE d18(_)
RECURSIVE d17(_)
RECURSIVE d16(_)
RECURSIVE d15(_)
RECURSIVE d14(_)
RECURSIVE d13(_)
RECURSIVE d12(_)
RECURSIVE d11(_)
RECURSIVE d10(_)
RECURSIVE d9(_)
RECURSIVE d8(_)
RECURSIVE d7(_)
RECURSIVE d6(_)
RECURSIVE d5(_)
RECURSIVE d4(_)
RECURSIVE d3(_)
RECURSIVE d2(_)
RECURSIVE d1(_)
d24(k) == k
d23(k) == IF k = 0 THEN 0 ELSE Max({d24(k - 1), d23(k - 1)})
d22(k) == IF k = 0 THEN 0 ELSE Max({d23(k - 1), d22(k - 1)})
d21(k) == IF k = 0 THEN 0 ELSE Max({d22(k - 1), d21(k - 1)})
d20(k) == IF k = 0 THEN 0 ELSE Max({d21(k - 1), d20(k - 1)})
d19(k) == IF k = 0 THEN 0 ELSE Max({d20(k - 1), d19(k - 1)})
d18(k) == IF k = 0 THEN 0 ELSE Max({d19(k - 1), d18(k - 1)})
d17(k) == IF k = 0 THEN 0 ELSE Max({d18(k - 1), d17(k - 1)})
d16(k) == IF k = 0 THEN 0 ELSE Max({d17(k - 1), d16(k - 1)})
d15(k) == IF k = 0 THEN 0 ELSE Max({d16(k - 1), d15(k - 1)})
d14(k) == IF k = 0 THEN 0 ELSE Max({d15(k - 1), d14(k - 1)})
d13(k) == IF k = 0 THEN 0 ELSE Max({d14(k - 1), d13(k - 1)})
d12(k) == IF k = 0 THEN 0 ELSE Max({d13(k - 1), d12(k - 1)})
d11(k) == IF k = 0 THEN 0 ELSE Max({d12(k - 1), d11(k - 1)})
d10(k) == IF k = 0 THEN 0 ELSE Max({d11(k - 1), d10(k - 1)})
d9(k) == IF k = 0 THEN 0 ELSE Max({d10(k - 1), d9(k - 1)})
d8(k) == IF k = 0 THEN 0 ELSE Max({d9(k - 1), d8(k - 1)})
d7(k) == IF k = 0 THEN 0 ELSE Max({d8(k - 1), d7(k - 1)})
d6(k) == IF k = 0 THEN 0 ELSE Max({d7(k - 1), d6(k - 1)})
d5(k) == IF k = 0 THEN 0 ELSE Max({d6(k - 1), d5(k - 1)})
d4(k) == IF k = 0 THEN 0 ELSE Max({d5(k - 1), d4(k - 1)})
d3(k) == IF k = 0 THEN 0 ELSE Max({d4(k - 1), d3(k - 1)})
d2(k) == IF k = 0 THEN 0 ELSE Max({d3(k - 1), d2(k - 1)})
d1(k) == IF k = 0 THEN 0 ELSE Max({d2(k - 1), d1(k - 1)})

TypeOK ==
    /\ n \in 0..3

Init ==
    /\ n = 0

A ==
    /\ n' = (n + 1) % 4

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* small
small == d1(n) = 0
===============================================================

---- recursive_chain.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT small
