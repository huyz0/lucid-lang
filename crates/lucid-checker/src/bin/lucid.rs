//! `lucid check model.lucid`: checks a model and prints the results.
//! `lucid check --json model.lucid` prints them as Lucid View JSON instead,
//! for the renderer (`web/lucid-react`) and the `lucid-render` image tool.

use std::process::ExitCode;

const USAGE: &str = "usage: lucid check <model.lucid>...\n       lucid check --json <model.lucid>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (json, files) = match args.split_first() {
        Some((cmd, rest)) if cmd == "check" => match rest.split_first() {
            Some((flag, files)) if flag == "--json" && files.len() == 1 => (true, files),
            Some((flag, _)) if flag == "--json" => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            _ if !rest.is_empty() => (false, rest),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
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
                if json {
                    print!("{}", lucid_checker::json::document(&src, &reports));
                    ok &= reports.iter().all(|r| r.all_hold());
                    continue;
                }
                for r in &reports {
                    print!("{}", lucid_checker::render(r));
                    ok &= r.all_hold();
                }
            }
            Err(diags) => {
                if json {
                    print!("{}", lucid_checker::json::errors(&src, &diags));
                    return ExitCode::from(2);
                }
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
