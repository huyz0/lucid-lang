//! Lucid in the browser: checks a model and returns Lucid View JSON, the
//! document the React renderer (`web/lucid-react`) draws.
//!
//! Built for `wasm32-unknown-unknown`, [`check`] is exported to JavaScript
//! with `wasm-bindgen`; natively it is an ordinary function.
//!
//! ```
//! let doc = lucid_wasm_viz::check_json("var x: 0..1 = 0\n");
//! assert!(doc.starts_with("{\"version\":1,\"models\":[{"));
//! ```

#![forbid(unsafe_code)]

mod explorer;
mod expressions;
pub use explorer::Explorer;
pub use expressions::expressions;

/// Completion candidates for a UTF-8 byte range. Only identifier tokens,
/// numeric line numbers and fixed checker labels cross as JSON.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn completions(src: &str, from: usize, to: usize) -> String {
    use std::fmt::Write;
    let Some(c) = lucid_checker::compile::references::complete(src, from, to) else {
        return "null".into();
    };
    let mut result = format!(
        r#"{{"context":"{}","expected":"{}","keywords":{:?},"symbols":["#,
        c.context,
        c.expected.as_deref().unwrap_or(""),
        c.keywords
    );
    for (i, s) in c.symbols.iter().enumerate() {
        if i > 0 {
            result.push(',');
        }
        write!(
            result,
            r#"["{}","{}","{}",{},{}]"#,
            s.name,
            s.kind,
            s.ty.as_deref().unwrap_or(""),
            s.line,
            s.preferred
        )
        .unwrap();
    }
    result.push_str("]}");
    result
}

/// Semantic symbol groups, with CodeMirror UTF-16 offsets. The first span
/// of each group is its declaration. No user text crosses as JSON strings.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn references(src: &str) -> String {
    use std::fmt::Write;
    let Some(symbols) = lucid_checker::compile::references::resolve(src) else {
        return "null".into();
    };
    let mut offsets = vec![0; src.len() + 1];
    let mut units = 0;
    for (byte, c) in src.char_indices() {
        offsets[byte] = units;
        units += c.len_utf16();
    }
    offsets[src.len()] = units;
    let mut result = String::from("[");
    for (i, s) in symbols.iter().enumerate() {
        if i > 0 {
            result.push(',');
        }
        write!(result, "[\"{}\",{}", s.kind, s.ambiguous).unwrap();
        for span in std::iter::once(&s.declaration).chain(&s.uses) {
            write!(
                result,
                ",[{},{}]",
                offsets[span.start as usize], offsets[span.end as usize]
            )
            .unwrap();
        }
        result.push(']');
    }
    result.push(']');
    result
}

/// Checks a model and returns its Lucid View JSON: the models and their
/// results, or the syntax and model errors.
pub fn check_json(src: &str) -> String {
    match lucid_checker::check(src) {
        Ok(reports) => lucid_checker::json::editor_document(src, &reports),
        Err(diags) => lucid_checker::json::editor_errors(src, &diags),
    }
}

/// [`check_json`] for JavaScript: `check(source)` returns the JSON text.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn check(src: &str) -> String {
    check_json(src)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_a_model() {
        let doc =
            check_json("model \"m\"\nvar x: 0..1 = 0\naction Up:\n    when x < 1\n    x += 1\n");
        assert!(doc.contains("\"name\":\"m\""), "{doc}");
        assert!(doc.contains("\"states\":2"), "{doc}");
    }

    #[test]
    fn view_colours_are_evaluated_in_source_order() {
        let doc = check_json(
            r#"var n: 0..1 = 0
action Up:
    when n == 0
    n = 1
view:
    n as state colours {0: "slate"}
    Up as transition {colour: "blue"}
    state when n >= 0 as colour "amber"
    state when n == 1 as colour "green"
"#,
        );
        assert!(doc.contains(r#""states":2"#), "{doc}");
        assert!(doc.contains(r#""colour":"amber","globals""#), "{doc}");
        assert!(doc.contains(r#""colour":"green","globals""#), "{doc}");
        assert!(doc.contains(r#""options":{"0":"slate"}"#), "{doc}");
        assert!(doc.contains(r#""options":{"colour":"blue"}"#), "{doc}");
    }

    #[test]
    fn editor_positions() {
        let error = check_json("var x: 0..1 = missing");
        assert!(
            error.contains(r#""line":1,"column":15,"endLine":1,"endColumn":22,"severity":"error""#),
            "{error}"
        );
        let warning = check_json("var x: 0..1 = 0\ncheck:\n    memory approximate");
        assert!(
            warning
                .contains(r#""severity":"warning","line":3,"column":5,"endLine":3,"endColumn":23"#),
            "{warning}"
        );
    }

    #[test]
    fn reports_errors() {
        let doc = check_json("var x: 5..1 = 5\n");
        assert!(
            doc.starts_with("{\"version\":1,\"models\":[],\"errors\":[{\"message\":"),
            "{doc}"
        );
    }
}
