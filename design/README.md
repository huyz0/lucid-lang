# Design

The concluded Qedo language design, synthesised from the ten style proposals in [`../proposals/`](../proposals/).

- [`qedo-spec-v0.md`](qedo-spec-v0.md): the v0 language specification (syntax, semantics, properties, checker engines, browser visualization, feature comparison, roadmap).
- [`evaluation.md`](evaluation.md): how the ten proposals were scored, verified facts about TLA+, Quint, Alloy 6, P and SPIN, and which ideas were taken from which proposal.
- [`gap-review.md`](gap-review.md): feature-by-feature comparison with TLA+, Quint, Alloy 6, P, SPIN, UPPAAL and nuXmv, and what was added, deferred or rejected for spec v0.3.
- [`flow-format.md`](flow-format.md): proofs from compiler output, what they cover, and how to add a language.
- [`induction.md`](induction.md): proofs for every size of a model, how to read the results, and what they cover.
- [`modules.md`](modules.md): how a model uses the declarations of another file.
- [`library.md`](library.md): built-in definitions for quorums, clocks and graphs.
- [`refinement.md`](refinement.md): how to check a detailed model against a simpler one.
- [`tla-export.md`](tla-export.md): writing a model for the tools of TLA+.
- [`patterns.md`](patterns.md): built-in models of locks, leases, retries and other common designs.
