//! `qedo export --tla`: writes a model for the tools of TLA+.

use super::{loader, parse_args, read, usage};
use qedo_checker::tla;
use std::path::Path;
use std::process::ExitCode;

/// A name TLA+ accepts for a module, which must also name its file.
fn module_name(path: &str) -> String {
    let stem = Path::new(path).file_stem().unwrap_or_default();
    let stem = stem.to_string_lossy();
    let keep = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
    let name: String = stem.chars().map(keep).collect();
    // TLC would read these instead of its own modules.
    let own = [
        "Bags",
        "FiniteSets",
        "Integers",
        "Naturals",
        "Reals",
        "Sequences",
        "TLC",
    ];
    // TLC cannot read a module with such a name.
    let keywords = [
        "ASSUME",
        "ASSUMPTION",
        "AXIOM",
        "COROLLARY",
        "LEMMA",
        "PROPOSITION",
        "THEOREM",
    ];
    // TLC looks at the fields of an event in the order in which it finds these
    // words, and the first line of the module names it.
    let fields = ["actor", "channel", "id", "kind", "msg", "name"];
    // `WF_x` and `SF_x` are the fairness of a step.
    let word = name.starts_with(|c: char| c.is_ascii_alphabetic());
    let fair = name.starts_with("WF_") || name.starts_with("SF_");
    let own = own.contains(&name.as_str()) || keywords.contains(&name.as_str());
    let own = own || fields.contains(&name.as_str());
    match word && !fair && !own {
        true => name,
        false => format!("M{name}"),
    }
}

pub(super) fn run(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &["--tla"], &["--out"]) else {
        return usage();
    };
    let ([path], true) = (args.files.as_slice(), args.flag("--tla")) else {
        return usage();
    };
    let src = match read(path) {
        Ok(src) => src,
        Err(code) => return code,
    };
    let err = ExitCode::from(2);
    let parsed = qedo_core::refine::parse(&src, Some(&loader(path)));
    let models = match parsed.has_errors() {
        true => Err(parsed.diagnostics.clone()),
        false => qedo_checker::compile::compile_unplaced(&src, &parsed.model),
    };
    let models = match models {
        Ok(models) => models,
        Err(errors) => {
            for d in &errors {
                eprintln!("{}", d.render(&src));
            }
            return err;
        }
    };
    let dir = Path::new(args.value("--out").unwrap_or("."));
    let write = |name: String, text: &str| {
        let file = dir.join(name);
        std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(&file, text))
            .map(|()| println!("{}", file.display()))
            .map_err(|e| eprintln!("ERROR cannot write {}: {e}", file.display()))
    };
    let base = module_name(path);
    for (k, m) in models.iter().enumerate() {
        let name = match models.len() {
            1 => base.clone(),
            _ => format!("{base}_{}", k + 1),
        };
        let e = match tla::export(m, &name) {
            Ok(e) => e,
            Err(why) => {
                let why = qedo_core::Diagnostic::error(why.span, why.message);
                let why = parsed.model.place(why);
                let (line, _) = qedo_core::LineIndex::new(&src).line_col(&src, why.span.start);
                // What is about a whole type has no line, but names the variable.
                let place = match why.span == qedo_core::Span::default() {
                    true => path.to_string(),
                    false => format!("{path}:{line}"),
                };
                eprintln!("UNSUPPORTED {place}: {}", why.message);
                return err;
            }
        };
        let mut files = vec![
            (format!("{name}.tla"), e.module),
            (format!("{name}.cfg"), e.config),
        ];
        for (rule, _, config) in e.possible {
            files.push((format!("{name}_{rule}.cfg"), config));
        }
        for (file, text) in files {
            if write(file, &text).is_err() {
                return err;
            }
        }
        for (rule, why) in &e.left_out {
            eprintln!("LEFT OUT {rule}: {why}");
        }
    }
    ExitCode::SUCCESS
}
