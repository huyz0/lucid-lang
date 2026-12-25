use qedo_trace::explore::{explore, Options, System};
use qedo_trace::{Event, Tracer};
use serde_json::json;
use std::sync::Mutex;

/// The main database, its copy, and what Zoe sees. Photo 0 is the old one,
/// and 1 is the new one.
#[derive(Default)]
struct Photos {
    main: i64,
    copy: i64,
    shown: i64,
}

struct Album {
    photos: Mutex<Photos>,
    diary: Tracer,
}

impl Album {
    /// Zoe saves her new photo, and then loads the page twice.
    fn visit(&self) -> usize {
        self.diary.checkpoint(1); // The copy may catch up here.
        let saved = self.save();
        for _ in 0..2 {
            self.diary.checkpoint(1); // And here.
            self.look(saved);
        }
        3
    }

    fn save(&self) -> i64 {
        let mut photos = self.photos.lock().unwrap();
        photos.main = 1;
        log(self.diary.step("save").single("Zoe"), &photos);
        photos.main
    }

    /// Reads from the copy if it is new enough.
    fn look(&self, saved: i64) {
        let mut photos = self.photos.lock().unwrap();
        photos.shown = if photos.copy >= saved { photos.copy } else { photos.main };
        log(self.diary.step("look").single("Zoe"), &photos);
    }

    /// The copy gets what is in the main database.
    fn catch_up(&self) {
        self.diary.checkpoint(2);
        let mut photos = self.photos.lock().unwrap();
        photos.copy = photos.main;
        log(self.diary.step("catch_up"), &photos);
    }
}

fn log(entry: Event, photos: &Photos) {
    let entry = entry.state("main", photos.main).state("copy", photos.copy);
    entry.state("shown", photos.shown).emit();
}

#[test]
fn new_photo() {
    let new_album = |diary| {
        let state = |album: &Album| {
            let photos = album.photos.lock().unwrap();
            json!({"main": photos.main, "copy": photos.copy, "shown": photos.shown})
        };
        System::new(Album { photos: Mutex::default(), diary }, state)
            .call("Zoe", |album| album.visit())
            .call("Copy", |album| album.catch_up())
    };
    explore("photo-copy.qed", new_album, &Options::default());
}
