use qedo_trace::explore::{explore, Options, System};
use qedo_trace::{Event, Tracer};
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::Mutex;

/// One seat, and a bank that can hold money. Seat 0: nobody has it.
#[derive(Default)]
struct Books {
    seat: u32,
    sold: bool,
    held: BTreeSet<u32>,
    paid: BTreeSet<u32>,
}

struct Theatre {
    books: Mutex<Books>,
    diary: Tracer,
}

impl Theatre {
    /// Returns whether the guest got the seat. They may still lose it again.
    fn buy(&self, guest: u32) -> bool {
        self.diary.checkpoint(guest); // The others may come in here.
        if !self.take_seat(guest) {
            return false;
        }
        self.diary.checkpoint(guest); // And here, on the way to the bank.
        self.hold_money(guest);
        self.diary.checkpoint(guest); // And here, on the way back.
        self.finish(guest);
        true
    }

    fn take_seat(&self, guest: u32) -> bool {
        let mut books = self.books.lock().unwrap();
        if books.seat != 0 {
            return false;
        }
        books.seat = guest;
        log(self.diary.step("take_seat").actor("Guest", guest), &books);
        true
    }

    fn hold_money(&self, guest: u32) {
        let mut books = self.books.lock().unwrap();
        books.held.insert(guest);
        log(self.diary.step("hold_money").actor("Guest", guest), &books);
    }

    fn finish(&self, guest: u32) {
        let mut books = self.books.lock().unwrap();
        let mine = books.seat == guest;
        if mine {
            books.sold = true;
        }
        log(self.diary.step("sell").actor("Guest", guest), &books);

        // Nobody can take a sold seat, so what we know stays true.
        books.held.remove(&guest);
        if mine {
            books.paid.insert(guest);
        }
        log(self.diary.step("settle").actor("Guest", guest), &books);
    }

    fn time_is_up(&self) -> bool {
        self.diary.checkpoint(3);
        let mut books = self.books.lock().unwrap();
        if books.seat == 0 || books.sold {
            return false;
        }
        books.seat = 0;
        log(self.diary.step("time_is_up"), &books);
        true
    }
}

fn log(entry: Event, books: &Books) {
    let entry = entry.state("seat", books.seat).state("sold", books.sold);
    entry.state("held", &books.held).state("paid", &books.paid).emit();
}

#[test]
fn one_seat() {
    let new_theatre = |diary| {
        let state = |theatre: &Theatre| {
            let books = theatre.books.lock().unwrap();
            json!({"seat": books.seat, "sold": books.sold, "held": books.held, "paid": books.paid})
        };
        System::new(Theatre { books: Mutex::default(), diary }, state)
            .call("Guest 1", |theatre| if theatre.buy(1) { 4 } else { 0 })
            .call("Guest 2", |theatre| if theatre.buy(2) { 4 } else { 0 })
            .call("Clock", |theatre| theatre.time_is_up())
    };
    explore("one-seat.qed", new_theatre, &Options::default());
}
