use super::{parse_args, usage, ExitCode};
use lucid_checker::conform::proof;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

pub(super) fn solve(
    solver: &str,
    ms: u32,
    query: &str,
    symbols: &[String],
) -> std::io::Result<(String, String)> {
    let mut cmd = Command::new(solver);
    if solver == "z3" {
        cmd.args(["-in", "-smt2", &format!("-t:{ms}")]);
    } else {
        cmd.args([
            "--lang=smt2",
            "--incremental",
            &format!("--tlimit-per={ms}"),
        ]);
    }
    let mut child = cmd.stdout(Stdio::piped()).stdin(Stdio::piped()).spawn()?;
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut result = String::new();
    let mut write_query = || -> std::io::Result<()> {
        let mut input = child.stdin.take().unwrap();
        input.write_all(query.as_bytes())?;
        out.read_line(&mut result)?;
        match result.trim() {
            "sat" => writeln!(input, "(get-value ({}))", symbols.join(" "))?,
            "unknown" => writeln!(input, "(get-info :reason-unknown)")?,
            _ => {}
        }
        Ok(())
    };
    let sent = write_query();
    let mut extra = String::new();
    let received = std::io::Read::read_to_string(&mut out, &mut extra);
    let status = child.wait()?;
    sent?;
    received?;
    if !status.success() || (result.trim() == "unsat" && !extra.trim().is_empty()) {
        return Err(std::io::Error::other(format!("{status} {result}{extra}")));
    }
    Ok((result.trim().into(), extra.trim().into()))
}

pub(super) fn run(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(
        rest,
        &["--compiler", "--lower"],
        &[
            "--model",
            "--attach",
            "--impl",
            "--action",
            "--solver",
            "--timeout-ms",
            "--smt-out",
            "--studio",
            "--flow",
        ],
    ) else {
        return usage();
    };
    if args.flag("--lower") || args.value("--flow").is_some() {
        return super::flow::run(&args);
    }
    let ([path], Some(ty), Some(key)) = (
        args.files.as_slice(),
        args.value("--impl"),
        args.value("--action"),
    ) else {
        return usage();
    };
    let solver = args.value("--solver").unwrap_or("z3");
    let Ok(ms) = args.value("--timeout-ms").unwrap_or("5000").parse::<u32>() else {
        return usage();
    };
    if ms == 0 || !matches!(solver, "z3" | "cvc5") {
        return usage();
    }
    let err = ExitCode::from(2);
    let project = if path.ends_with(".lucid") {
        if args.value("--model").is_some() || args.flag("--compiler") {
            return usage();
        }
        super::attach::project(path, &args).map(|(p, _)| p)
    } else if args.value("--attach").is_some() {
        return usage();
    } else {
        super::project(path, args.value("--model"))
    };
    let Ok(project) = project else {
        return err;
    };

    if project.aliases().values().any(|field| field.contains('.')) {
        eprintln!("{path}: nested fields need --lower");
        return err;
    }

    let mut report = super::studio::Report::new(&project, Some(ty));
    let checked = if args.flag("--compiler") {
        match super::resolve::resolve(&project, ty, key) {
            Ok(target) => {
                eprintln!(
                    "{}:{}: resolved {ty}.{key}",
                    project.files[target.file].display(),
                    target.line
                );
                proof::generate_at(&project, ty, key, &target)
            }
            Err(e) => {
                eprintln!("resolution failed: {e}");
                return err;
            }
        }
    } else {
        proof::generate_for_project(&project, ty, key)
    };
    let plan = match checked {
        Ok(p) => p,
        Err(e) => {
            eprintln!("UNSUPPORTED {ty} {key}: {e}");
            report.add(key, &proof::project_sites(&project, key));
            report.diagnose(key, "action");
            if let Some(out) = args.value("--studio") {
                if let Err(reason) = report.proof(out, key, "UNSUPPORTED", "action", "", &e) {
                    eprintln!("ERROR {reason}");
                }
            }
            return err;
        }
    };
    println!(
        "{ty} {key} using {solver}. {}\nScope: {}",
        proof::ASSUMPTIONS,
        plan.scope
    );
    if let Some(dir) = args.value("--smt-out") {
        let root = std::path::Path::new(dir);
        if let Err(e) = std::fs::create_dir_all(root).and_then(|_| {
            for query in &plan.queries {
                std::fs::File::create_new(root.join(format!("{}.smt2", query.label)))?
                    .write_all(query.smt.as_bytes())?;
            }
            Ok(())
        }) {
            eprintln!("ERROR exporting to {dir}: {e}");
            return err;
        }
    }
    report.add(key, &plan.sites);
    let finish = |report: &super::studio::Report,
                  status: &str,
                  label: &str,
                  details: &str,
                  code: ExitCode| {
        if let Some(out) = args.value("--studio") {
            if let Err(e) = report.proof(out, key, status, label, details, plan.scope) {
                eprintln!("ERROR {e}");
                return err;
            }
        }
        code
    };
    for query in &plan.queries {
        let label = query.label;
        let (answer, details) = match solve(solver, ms, &query.smt, &query.symbols) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("ERROR {solver}: {e}");
                return err;
            }
        };
        match answer.as_str() {
            "unsat" => println!("  {label}: unsat"),
            "sat" => {
                println!("COUNTEREXAMPLE {label} {details}");
                report.prioritize(key, &details);
                report.diagnose(key, label);
                return finish(
                    &report,
                    "COUNTEREXAMPLE",
                    label,
                    &details,
                    ExitCode::FAILURE,
                );
            }
            "unknown" if details.to_lowercase().contains("timeout") => {
                eprintln!("TIMEOUT {label}");
                report.diagnose(key, label);
                return finish(&report, "TIMEOUT", label, &details, err);
            }
            "unknown" => {
                eprintln!("UNKNOWN {label} {details}");
                report.diagnose(key, label);
                return finish(&report, "UNKNOWN", label, &details, err);
            }
            _ => {
                eprintln!("ERROR {solver}: {answer} {details}");
                return err;
            }
        }
    }
    if plan.partial {
        eprintln!("UNSUPPORTED delegated call");
        report.diagnose(key, "early-refusal");
        return finish(&report, "UNSUPPORTED", "early-refusal", "", err);
    }
    println!("PROVED {ty} {key}");
    finish(&report, "PROVED", "action", "", ExitCode::SUCCESS)
}
