//! Prints every reachable state of a model, one per line (for debugging and
//! for comparing with other tools): `cargo run --example states model.qed`.

fn main() {
    let path = std::env::args().nth(1).expect("usage: states <model.qed>");
    let src = std::fs::read_to_string(&path).expect("readable file");
    let parsed = qedo_core::parse(&src);
    let models = qedo_checker::compile::compile(&src, &parsed.model).expect("a valid model");
    for m in models {
        let init = qedo_checker::explore::initial_states(&m).expect("initial states");
        let (ex, _) = qedo_checker::explore::explore(&m, init);
        for i in 0..ex.graph.states.len() as u32 {
            let s = ex.graph.state(i);
            let parts: Vec<String> = s
                .iter()
                .enumerate()
                .map(|(i, v)| format!("{}={}", m.slots[i].name, m.show(v)))
                .collect();
            println!("{}", parts.join(" "));
        }
    }
}
