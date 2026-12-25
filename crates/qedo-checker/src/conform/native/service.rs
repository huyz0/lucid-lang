use qedo_core::ast::{ActorItem, Annotation, ItemKind, Model};

fn entry(buf: &mut String, key: &str, value: &str) -> Result<(), String> {
    if value.contains(['\r', '\n']) {
        return Err("expected single-line service mapping".into());
    }
    buf.push_str(&format!("{key}: {value}\n"));
    Ok(())
}
fn endpoint(buf: &mut String, key: &str, method: &str, tag: &Annotation) -> Result<(), String> {
    let [(_, arg)] = tag.args.as_slice() else {
        return Err("expected one endpoint".into());
    };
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
                        "reset" => endpoint(&mut buf, "reset", "POST ", tag)?,
                        "observe" => endpoint(&mut buf, "observe", "GET ", tag)?,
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
            ItemKind::Actor(actor) => {
                if !tags.is_empty() {
                    return Err("service endpoints belong on the model and actions".into());
                }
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
fn action(buf: &mut String, key: &str, tags: &[Annotation]) -> Result<(), String> {
    let [tag] = tags else {
        return Err(format!("expected one endpoint for {key}"));
    };
    if tag.name.name != "bind" {
        return Err(format!("expected @bind for {key}"));
    }
    endpoint(buf, &format!("action.{key}"), "POST ", tag)
}
