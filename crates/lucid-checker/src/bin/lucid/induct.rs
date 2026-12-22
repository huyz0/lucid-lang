//! `lucid induct`: proves the rules of a model for every size.

use super::{loader, parse_args, read, usage};
use lucid_induct::{prove, Limits, Verdict, Z3};
use std::path::Path;
use std::process::ExitCode;

fn export(dir: &Path, first: usize, scripts: &[String]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (i, script) in scripts.iter().enumerate() {
        std::fs::write(dir.join(format!("{:04}.smt2", first + i)), script)?;
    }
    Ok(())
}

pub(super) fn run(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &[], &["--timeout-ms", "--max-size", "--smt-out"]) else {
        return usage();
    };
    let ms = args.value("--timeout-ms").unwrap_or("10000").parse::<u32>();
    let size = args.value("--max-size").unwrap_or("3").parse::<i64>();
    let ([path], Ok(ms @ 1..), Ok(size @ 1..=8)) = (args.files.as_slice(), ms, size) else {
        return usage();
    };
    let src = match read(path) {
        Ok(src) => src,
        Err(code) => return code,
    };
    let err = ExitCode::from(2);
    // The checker finds mistakes in the model with better messages.
    let parsed = lucid_core::refine::parse(&src, Some(&loader(path)));
    let errors = match parsed.has_errors() {
        true => parsed.diagnostics.clone(),
        false => lucid_checker::compile::compile(&src, &parsed.model)
            .err()
            .unwrap_or_default(),
    };
    if !errors.is_empty() {
        for d in &errors {
            eprintln!("{}", d.render(&src));
        }
        return err;
    }
    let z3 = Z3 {
        program: "z3".into(),
        timeout: ms,
    };
    let mut asked = 0;
    let mut ask = |scripts: &[String]| {
        if let Some(dir) = args.value("--smt-out") {
            export(Path::new(dir), asked, scripts)?;
        }
        asked += scripts.len();
        z3.ask(scripts)
    };
    let report = match prove(&src, &parsed.model, Limits { size }, &mut ask) {
        Ok(Ok(report)) => report,
        Ok(Err((why, line))) => {
            eprintln!("UNSUPPORTED {path}:{line}: {why}");
            return err;
        }
        Err(e) => {
            eprintln!("ERROR {e}");
            return err;
        }
    };
    match report.swept.as_slice() {
        [] => println!("{path}, for this size"),
        swept => println!("{path}, for every {}", swept.join(" and ")),
    }
    let mut stuck = false;
    let mut broken = false;
    for rule in &report.rules {
        let name = &rule.name;
        let more = |text: &str| text.replace('\n', "\n    ");
        match &rule.verdict {
            Verdict::Proved => println!("PROVED {name}"),
            Verdict::Broken(state) => {
                broken = true;
                println!("BROKEN {name}: not true at the start\n    {}", more(state));
            }
            Verdict::NotInductive(step) => {
                stuck = true;
                println!("NOT PROVED {name}\n    {}", more(step));
            }
            Verdict::Unknown(why) => println!("UNKNOWN {name}: {why}"),
            Verdict::Skipped(why) => println!("not covered: {name}: {why}"),
        }
    }
    if stuck {
        println!(
            "\nA state shown under NOT PROVED follows every rule that is proved, but may never\n\
             occur. Then add a rule that excludes it. `lucid check` finds states that do occur."
        );
    }
    if report.proved() {
        ExitCode::SUCCESS
    } else if broken {
        ExitCode::FAILURE
    } else {
        err
    }
}
