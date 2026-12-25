use qedo_trace::explore::{explore, Options, System};
use qedo_trace::Tracer;
use serde_json::json;
use std::sync::Mutex;

struct Team {
    admins: Mutex<Vec<u32>>,
    diary: Tracer,
}

impl Team {
    /// Lets an admin leave, but never the last one.
    fn leave(&self, admin: u32) -> bool {
        self.diary.checkpoint(admin); // The other one may come in here.
        let mut admins = self.admins.lock().unwrap();
        let enough = admins.len() > 1;
        if !enough {
            return false;
        }
        admins.retain(|other| *other != admin);
        self.diary.step("leave").actor("Admin", admin).state("admins", &*admins).emit();
        true
    }
}

#[test]
fn last_admin() {
    let new_team = |diary| {
        let admins = Mutex::new(vec![1, 2]);
        let state = |team: &Team| json!({"admins": *team.admins.lock().unwrap()});
        System::new(Team { admins, diary }, state)
            .call("Admin 1", |team| team.leave(1))
            .call("Admin 2", |team| team.leave(2))
    };
    explore("last-admin.qed", new_team, &Options::default());
}
