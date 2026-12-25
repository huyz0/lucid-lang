use qedo_core::ast::{ActorItem, Annotation, Ident, ItemKind, Model, StrLit};

fn entry(buf: &mut String, key: &str, value: &str) -> Result<(), String> {
    if value.contains(['\r', '\n']) {
        return Err("expected single-line service mapping".into());
    }
    buf.push_str(&format!("{key}: {value}\n"));
    Ok(())
}
type Argument = (Option<Ident>, StrLit);
fn only(tag: &Annotation) -> Result<&Argument, String> {
    match tag.args.as_slice() {
        [arg] => Ok(arg),
        _ => Err("expected one endpoint".into()),
    }
}
fn endpoint(buf: &mut String, key: &str, method: &str, (_, arg): &Argument) -> Result<(), String> {
    let path = arg
        .value
        .strip_prefix(method)
        .ok_or_else(|| format!("expected {method}for {key}"))?;
    entry(buf, key, path)
}

pub fn service_config(m: &Model, origin: &str) -> Result<String, String> {
    let mut buf = String::new();
    let mut located = false;
    for item in &m.items {
        let tags = m.annotations_for(item.span);
        match &item.kind {
            ItemKind::Model(name) => {
                entry(&mut buf, "model", &super::super::bind::word(&name.value))?;
                for tag in tags {
                    match tag.name.name.as_str() {
                        "location" => {
                            let [(Some(key), value)] = tag.args.as_slice() else {
                                return Err("expected service URL".into());
                            };
                            if located || key.name != "url" || value.value != origin {
                                return Err("expected one URL matching --base-url".into());
                            }
                            located = true;
                        }
                        "reset" => endpoint(&mut buf, "reset", "POST ", only(tag)?)?,
                        "observe" => endpoint(&mut buf, "observe", "GET ", only(tag)?)?,
                        _ => return Err("unexpected service model annotation".into()),
                    }
                }
            }
            ItemKind::Var(v) => {
                for tag in tags {
                    if tag.name.name != "field" {
                        return Err("service requires all state".into());
                    }
                    entry(
                        &mut buf,
                        &format!("state.{}", v.name.name),
                        &tag.args[0].1.value,
                    )?;
                }
            }
            ItemKind::Action(a) => action(&mut buf, &a.name.name, tags)?,
            ItemKind::Use {
                alias: Some(alias), ..
            } => from_module(&mut buf, &alias.name, tags)?,
            ItemKind::Actor(actor) => {
                from_module(&mut buf, &actor.name.name, tags)?;
                for member in &actor.items {
                    match member {
                        ActorItem::Action(a) => action(
                            &mut buf,
                            &format!("{}.{}", actor.name.name, a.name.name),
                            m.annotations_for(a.span),
                        )?,
                        ActorItem::Var(_) => return Err("service requires global state".into()),
                        _ => (),
                    }
                }
            }
            _ => (),
        }
    }
    if !located {
        return Err("missing service URL".into());
    }
    Ok(buf)
}
/// `@action("grab", "POST /grab")` for the actions that come from a module.
fn from_module(buf: &mut String, owner: &str, tags: &[Annotation]) -> Result<(), String> {
    for tag in tags {
        match (tag.name.name.as_str(), tag.args.as_slice()) {
            ("action", [(_, name), at]) => {
                endpoint(buf, &format!("action.{owner}.{}", name.value), "POST ", at)?;
            }
            ("ignore", _) => return Err("a service needs every action".into()),
            _ => return Err("an endpoint belongs to the model or an action".into()),
        }
    }
    Ok(())
}
fn action(buf: &mut String, key: &str, tags: &[Annotation]) -> Result<(), String> {
    let [tag] = tags else {
        return Err(format!("expected one endpoint for {key}"));
    };
    if tag.name.name != "bind" {
        return Err(format!("expected @bind for {key}"));
    }
    endpoint(buf, &format!("action.{key}"), "POST ", only(tag)?)
}
