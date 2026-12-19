---- MODULE Dining ----
\* Mirror of crates/lucid-core/tests/scenarios/dining_philosophers.lucid
\* (N = 5, forks taken in order, a meal counter, strongly fair processes).
\* DiningWeak.cfg uses weak fairness, under which a philosopher can starve.
EXTENDS Naturals
CONSTANT Strong
VARIABLES holder, meals, pc
vars == <<holder, meals, pc>>
N == 5
Phil == 1..N
None == 0
Left(p) == p
Right(p) == (p % N) + 1
First(p) == IF p = N THEN Right(p) ELSE Left(p)
Second(p) == IF p = N THEN Left(p) ELSE Right(p)
Init == holder = [f \in 1..N |-> None] /\ meals = [p \in Phil |-> 0] /\ pc = [p \in Phil |-> "think"]
Think(p) == pc[p] = "think" /\ holder[First(p)] = None
            /\ holder' = [holder EXCEPT ![First(p)] = p]
            /\ pc' = [pc EXCEPT ![p] = "take_second"] /\ UNCHANGED meals
TakeSecond(p) == pc[p] = "take_second" /\ holder[Second(p)] = None
                 /\ holder' = [holder EXCEPT ![Second(p)] = p]
                 /\ pc' = [pc EXCEPT ![p] = "eat"] /\ UNCHANGED meals
Eat(p) == pc[p] = "eat" /\ meals' = [meals EXCEPT ![p] = (@ + 1) % 4]
          /\ holder' = [holder EXCEPT ![First(p)] = None, ![Second(p)] = None]
          /\ pc' = [pc EXCEPT ![p] = "think"]
Proc(p) == Think(p) \/ TakeSecond(p) \/ Eat(p)
Next == \E p \in Phil : Proc(p)
Fair == IF Strong THEN \A p \in Phil : SF_vars(Proc(p)) ELSE \A p \in Phil : WF_vars(Proc(p))
Spec == Init /\ [][Next]_vars /\ Fair
OneHolder == \A p, q \in Phil : p /= q => ~(pc[p] = "eat" /\ pc[q] = "eat" /\ (Left(p) = Right(q) \/ Right(p) = Left(q)))
Eats == \A p \in Phil : (pc[p] = "take_second") ~> (pc[p] = "eat")
====
