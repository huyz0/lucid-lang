use qedo_trace::explore::{explore, Options, System};
use qedo_trace::Tracer;
use serde_json::json;
use std::sync::Mutex;

/// The text is only a number here: how many changes are in it.
#[derive(Default)]
struct Text {
    changes: i64,
    version: i64,
}

struct Page {
    text: Mutex<Text>,
    diary: Tracer,
}

impl Page {
    /// Opens the page, changes the text, and saves it.
    fn edit(&self, writer: u32) -> usize {
        self.diary.checkpoint(writer); // The other one may come in here.
        let text = self.text.lock().unwrap();
        let (copy, seen) = (text.changes, text.version);
        self.log("open", writer, &text);
        drop(text);
        self.diary.checkpoint(writer); // And here.
        if self.save(writer, copy + 1, seen) {
            2
        } else {
            1
        }
    }

    fn save(&self, writer: u32, changes: i64, seen: i64) -> bool {
        let mut text = self.text.lock().unwrap();
        if seen != text.version {
            return false;
        }
        text.changes = changes;
        text.version += 1;
        self.log("save", writer, &text);
        true
    }

    fn log(&self, step: &str, writer: u32, text: &Text) {
        let step = self.diary.step(step).actor("Writer", writer);
        step.state("changes", text.changes).state("version", text.version).emit();
    }
}

#[test]
fn shared_page() {
    let new_page = |diary| {
        let text = Mutex::new(Text::default());
        let state = |page: &Page| {
            let text = page.text.lock().unwrap();
            json!({"changes": text.changes, "version": text.version})
        };
        System::new(Page { text, diary }, state)
            .call("Writer 1", |page| page.edit(1))
            .call("Writer 2", |page| page.edit(2))
    };
    explore("shared-page.qed", new_page, &Options::default());
}
