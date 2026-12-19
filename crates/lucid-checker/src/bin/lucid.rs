//! `lucid check model.lucid`: checks a model and prints the results.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, files) = match args.split_first() {
        Some((c, rest)) if c == "check" => (c.as_str(), rest),
        _ => {
            eprintln!("usage: lucid check <model.lucid>...");
            return ExitCode::from(2);
        }
    };
    let _ = cmd;
    if files.is_empty() {
        eprintln!("usage: lucid check <model.lucid>...");
        return ExitCode::from(2);
    }
    let mut ok = true;
    for path in files {
        let src = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{path}: {e}");
                return ExitCode::from(2);
            }
        };
        match lucid_checker::check(&src) {
            Ok(reports) => {
                for r in &reports {
                    print!("{}", lucid_checker::render(r));
                    ok &= r.all_hold();
                }
            }
            Err(diags) => {
                for d in diags {
                    eprintln!("{path}:\n{}\n", d.render(&src));
                }
                return ExitCode::from(2);
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
