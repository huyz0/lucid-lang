use qedo_trace::explore::{explore, Options, System};
use qedo_trace::Tracer;
use serde_json::json;
use std::sync::Mutex;

/// Versions of the price. A tag with 0 is missing.
struct Prices {
    book: i64,
    tag: i64,
}

struct Shelf {
    prices: Mutex<Prices>,
    diary: Tracer,
}

impl Shelf {
    /// Looks for a tag, and makes one if there is none.
    fn visit(&self) -> usize {
        self.diary.checkpoint(1); // The owner may come in here.
        let prices = self.prices.lock().unwrap();
        if prices.tag != 0 {
            return 0;
        }
        let seen = prices.book;
        self.log("look", "Visitor", &prices);
        drop(prices);
        self.diary.checkpoint(1); // And here.
        self.write("fill", "Visitor", seen);
        2
    }

    /// Changes the book first, and then the tag.
    fn new_price(&self) -> usize {
        self.diary.checkpoint(2); // The visitor may come in here.
        let mut prices = self.prices.lock().unwrap();
        prices.book = 2;
        self.log("save", "Owner", &prices);
        drop(prices);
        self.diary.checkpoint(2); // And here.
        self.write("new_tag", "Owner", 2);
        2
    }

    fn write(&self, step: &str, actor: &str, version: i64) {
        let mut prices = self.prices.lock().unwrap();
        if prices.tag < version {
            prices.tag = version;
        }
        self.log(step, actor, &prices);
    }

    fn log(&self, step: &str, actor: &str, prices: &Prices) {
        let step = self.diary.step(step).single(actor);
        step.state("book", prices.book).state("tag", prices.tag).emit();
    }
}

#[test]
fn old_price() {
    let new_shelf = |diary| {
        let prices = Mutex::new(Prices { book: 1, tag: 0 });
        let state = |shelf: &Shelf| {
            let prices = shelf.prices.lock().unwrap();
            json!({"book": prices.book, "tag": prices.tag})
        };
        System::new(Shelf { prices, diary }, state)
            .call("Visitor", |shelf| shelf.visit())
            .call("Owner", |shelf| shelf.new_price())
    };
    explore("old-price.qed", new_shelf, &Options::default());
}
