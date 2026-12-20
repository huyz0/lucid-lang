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

/// Checks a model and returns its Lucid View JSON: the models and their
/// results, or the syntax and model errors.
pub fn check_json(src: &str) -> String {
    match lucid_checker::check(src) {
        Ok(reports) => lucid_checker::json::document(src, &reports),
        Err(diags) => lucid_checker::json::errors(src, &diags),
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
    fn reports_errors() {
        let doc = check_json("var x: 5..1 = 5\n");
        assert!(
            doc.starts_with("{\"version\":1,\"models\":[],\"errors\":[{\"message\":"),
            "{doc}"
        );
    }
}
