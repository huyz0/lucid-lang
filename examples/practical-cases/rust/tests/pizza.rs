use qedo_trace::explore::{explore, Options, System};
use qedo_trace::Tracer;
use serde_json::json;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Order {
    Unknown,
    Waiting,
    InOven,
    Cancelled,
}

/// Knows about one order.
struct Kitchen {
    order: Mutex<Order>,
    diary: Tracer,
}

impl Kitchen {
    fn order_arrives(&self) {
        self.diary.checkpoint(1); // The others may come in here.
        let mut order = self.order.lock().unwrap();
        if *order == Order::Unknown {
            *order = Order::Waiting;
        }
        self.log("order_arrives", *order);
    }

    fn cancel_arrives(&self) {
        self.diary.checkpoint(2);
        let mut order = self.order.lock().unwrap();
        if *order != Order::InOven {
            *order = Order::Cancelled;
        }
        self.log("cancel_arrives", *order);
    }

    fn bake(&self) -> bool {
        self.diary.checkpoint(3);
        let mut order = self.order.lock().unwrap();
        if *order != Order::Waiting {
            return false;
        }
        *order = Order::InOven;
        self.log("bake", *order);
        true
    }

    fn log(&self, step: &str, order: Order) {
        self.diary.step(step).state("order", format!("{order:?}")).emit();
    }
}

#[test]
fn pizza_order() {
    let new_kitchen = |diary| {
        let order = Mutex::new(Order::Unknown);
        let state = |kitchen: &Kitchen| {
            let order = *kitchen.order.lock().unwrap();
            json!({"order": format!("{order:?}")})
        };
        System::new(Kitchen { order, diary }, state)
            .call("Order", |kitchen| kitchen.order_arrives())
            .call("Cancel", |kitchen| kitchen.cancel_arrives())
            .call("Cook", |kitchen| kitchen.bake())
    };
    explore("pizza-order.qed", new_kitchen, &Options::default());
}
