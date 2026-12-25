use super::{parse_args, usage, Args, ExitCode};
use qedo_checker::conform::native;

pub(super) fn annotated(text: &str, args: &Args) -> Result<Option<qedo_core::ast::Model>, String> {
    let model = qedo_core::parse(text).model;
    if model.annotations.is_empty() {
        return Ok(None);
    }
    if args.value("--attach").is_some() || header(text)?.is_some() {
        return Err("cannot combine native annotations with legacy attachments".into());
    }
    Ok(Some(model))
}
use qedo_checker::conform::attach::{self, Attachment};
use qedo_checker::conform::bind;
use std::{fs, io::Write, path::Path};

/// The model with the declarations of its modules, once it is known to be right.
fn whole(path: &str, text: &str) -> qedo_core::ast::Model {
    qedo_core::refine::parse(text, Some(&super::loader(path))).model
}

pub(super) fn bindings(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &["--resolve"], &[]) else {
        return usage();
    };
    let [path] = args.files.as_slice() else {
        return usage();
    };
    let Ok((source, _)) = super::model(path, None) else {
        return ExitCode::from(2);
    };
    let parsed = qedo_core::parse(&source);
    let whole = whole(path, &source);
    let result = header(&source).and_then(|legacy| {
        if legacy.is_some() {
            return Err("bindings requires native annotations without an attachment header".into());
        }
        if args.flag("--resolve") {
            native::discover_bindings(Path::new(path), &parsed.model, Some(&whole))
        } else {
            native::bindings(Path::new(path), &parsed.model, Some(&whole))
        }
    });
    match result {
        Ok(plan) => {
            println!("{}", plan.report());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            ExitCode::from(2)
        }
    }
}

pub(super) fn locations(rest: &[String]) -> ExitCode {
    let [path] = rest else { return usage() };
    let Ok((source, _)) = super::model(path, None) else {
        return ExitCode::from(2);
    };
    let parsed = qedo_core::parse(&source);
    match qedo_checker::conform::native::locations(Path::new(path), &parsed.model) {
        Ok(locations) => {
            for (offset, files) in locations {
                let line = source[..offset as usize].matches('\n').count() + 1;
                for file in files {
                    println!("{path}:{line} {}", file.display());
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            ExitCode::from(2)
        }
    }
}

pub fn discover(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(
        rest,
        &["--inline"],
        &["--to", "--host", "--reset", "--observe", "--package", "-o"],
    ) else {
        return usage();
    };
    if args.value("--to").is_none() {
        return usage();
    }
    let config = match generated(&args, true) {
        Ok(text) => text,
        Err(code) => return code,
    };
    let Some(out) = args.value("-o") else {
        print!("{config}");
        return ExitCode::SUCCESS;
    };
    // People edit the mapping, so it is never replaced.
    match fs::File::create_new(out).and_then(|mut f| f.write_all(config.as_bytes())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{out}: {e}");
            ExitCode::from(2)
        }
    }
}

/// The adapter for a `.qed` model, or with `discover` its mapping.
pub(super) fn generated(args: &Args, discover: bool) -> Result<String, ExitCode> {
    let [path] = args.files.as_slice() else {
        return Err(usage());
    };
    if !path.ends_with(".qed") || args.value("--model").is_some() {
        return Err(usage());
    }
    let (text, m) = super::model(path, None)?;
    generate(args, path, &text, &m, discover).map_err(|e| {
        eprintln!("{path}: {e}");
        ExitCode::from(2)
    })
}

fn header(text: &str) -> Result<Option<String>, String> {
    let mut block = None;
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            continue;
        }
        if !line.starts_with('#') {
            break;
        }
        match line {
            "# @qedo.attach" if block.is_none() => {
                block = Some(String::new());
                inside = true;
            }
            "# @qedo.end" if inside => inside = false,
            "# @qedo.attach" | "# @qedo.end" => return Err("unexpected attachment marker".into()),
            _ if inside => {
                let buf = block.as_mut().unwrap();
                buf.push_str(line[1..].trim_start());
                buf.push('\n');
            }
            _ => (),
        }
    }
    if inside {
        return Err("missing # @qedo.end".into());
    }
    Ok(block)
}

pub(super) fn config(text: &str, sidecar: Option<&str>) -> Result<String, String> {
    match (header(text)?, sidecar) {
        (Some(s), None) => Ok(s),
        (None, Some(p)) => fs::read_to_string(p).map_err(|e| format!("{p}: {e}")),
        _ => Err("provide exactly one attachment via --attach or # @qedo.attach".into()),
    }
}

fn load(path: &str, config: &str) -> Result<(Attachment, std::path::PathBuf, String), String> {
    let mapping = Attachment::parse(config)?;
    let source = Path::new(path)
        .parent()
        .unwrap()
        .join(mapping.get("source")?);
    let src = fs::read_to_string(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    Ok((mapping, source, src))
}

pub(super) fn project(
    path: &str,
    args: &Args,
) -> Result<
    (
        qedo_checker::conform::project::Project,
        qedo_checker::ir::Model,
    ),
    ExitCode,
> {
    let (text, m) = super::model(path, None)?;
    annotated(&text, args)
        .and_then(|ast| {
            if let Some(ast) = ast {
                return native::direct_project(
                    Path::new(path),
                    &text,
                    &ast,
                    &whole(path, &text),
                    &m,
                    args.value("--action").unwrap(),
                );
            }
            config(&text, args.value("--attach"))
                .and_then(|s| load(path, &s))
                .and_then(|(mapping, file, src)| mapping.project(text, &m, file, src))
        })
        .map(|p| (p, m))
        .map_err(|e| {
            eprintln!("{path}: {e}");
            ExitCode::from(2)
        })
}

pub(super) fn instrument(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(
        rest,
        &[],
        &["--attach", "--impl", "--action", "--actor-id", "-o"],
    ) else {
        return usage();
    };
    let (Some(path), Some(ty), Some(key), Some(out)) = (
        args.model_path(),
        args.value("--impl"),
        args.value("--action"),
        args.value("-o"),
    ) else {
        return usage();
    };
    let Ok((p, m)) = project(path, &args) else {
        return ExitCode::from(2);
    };
    let result =
        qedo_checker::conform::instrument::attached(&p, &m, ty, key, args.value("--actor-id"))
            .and_then(|copy| {
                fs::File::create_new(out)
                    .and_then(|mut file| file.write_all(copy.as_bytes()))
                    .map_err(|e| format!("{out}: {e}"))
            });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{path}: {e}");
            ExitCode::from(2)
        }
    }
}

fn generate(
    args: &Args,
    path: &str,
    text: &str,
    m: &qedo_checker::ir::Model,
    discover: bool,
) -> Result<String, String> {
    if let Some(ast) = annotated(text, args)? {
        if discover {
            return Err("use bindings --resolve for native annotations".into());
        }
        return native::adapter(Path::new(path), &ast, &whole(path, text), m);
    }
    let config = if discover {
        let source = args.value("--to").unwrap();
        let go = source.ends_with(".go");
        let host = match args.value("--host") {
            Some(host) => host,
            None if bind::word(&m.name) == m.name => &m.name,
            None => return Err("name the type with --host, as the model has another name".into()),
        };
        let reset = args.value("--reset");
        let observe = args.value("--observe");
        if [
            source,
            host,
            reset.unwrap_or(""),
            observe.unwrap_or(""),
            args.value("--package").unwrap_or(""),
        ]
        .iter()
        .any(|s| s.contains(['\r', '\n']))
        {
            return Err("expected single-line attachment options".into());
        }
        let mut base = format!("source: {source}\nhost: {host}\n");
        let (_, file, src) = load(path, &base)?;
        let lang = file.extension().and_then(|x| x.to_str()).unwrap_or("");
        let all: Vec<_> = m.slots.iter().map(|s| s.name.as_str()).collect();
        let usual = if go {
            ["Reset", "Observe"]
        } else {
            ["reset", "observe"]
        };
        // A type without them can still fit: the adapter reads its fields.
        for (key, given, usual) in [("reset", reset, usual[0]), ("observe", observe, usual[1])] {
            let fits = given.is_some()
                || attach::declares_one(lang, &src, host, usual)?
                    && bind::usual(m, lang, &[&src], host, &all, key, usual)?;
            if fits {
                base.push_str(&format!("{key}: {}\n", given.unwrap_or(usual)));
            }
        }
        if let Some(p) = args.value("--package") {
            base.push_str(&format!("package: {p}\n"));
        }
        attach::discover(m, go, &base)?
    } else {
        config(text, args.value("--attach"))?
    };
    let (mapping, source, src) = load(path, &config)?;
    let code = native::with_package(&source, &src, vec![src.clone()]);
    let code: Vec<_> = code.iter().map(String::as_str).collect();
    let adapter = mapping.generate(m, &source, &src, &code)?;
    Ok(if discover && args.flag("--inline") {
        format!(
            "# @qedo.attach\n# {}# @qedo.end\n",
            config.replace('\n', "\n# ").trim_end_matches("# ")
        )
    } else if discover {
        config
    } else {
        adapter
    })
}
