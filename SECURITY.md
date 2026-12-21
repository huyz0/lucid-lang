# Security

Please report a security problem privately, through **Report a vulnerability** on the repository's [Security page](https://github.com/huyz0/lucid-lang/security), not in a public issue. Say which version or commit you used and how to reproduce it.

Only the latest version gets fixes.

What Lucid does with your files:

- `lucid check` reads a model and runs nothing from it. A large model can use much memory and time; `--max-states` and `--time-limit` bound both.
- `lucid resolve`, `lucid prove` and `lucid instrument` with a source project start the compilers and solvers on your `PATH` (`rustc`, `go`, `java`, `node`, `z3`, `cvc5`). Building a project can run its code, so use them only on projects you trust.
- `lucid service` sends requests to the address you give it, and changes what is there. Point it only at a service you can throw away.
- Lucid Studio runs in the browser tab and sends models nowhere.
