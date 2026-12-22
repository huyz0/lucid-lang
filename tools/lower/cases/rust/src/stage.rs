//! An enum that a model describes with its number.

#[derive(Clone, Copy, PartialEq)]
pub enum Stage {
    New,
    Running { since: u32 },
    Done,
}

// host: Job
pub struct Job {
    stage: Stage,
    runs: u32,
}

impl Job {
    // expect: proved
    fn start(&mut self) -> bool {
        if let Stage::New = self.stage {
            self.stage = Stage::Running { since: self.runs };
            return true;
        }
        false
    }

    // expect: wrong guard
    fn restart(&mut self) -> bool {
        match self.stage {
            Stage::Running { since } if since > 3 => false,
            Stage::Running { .. } => false,
            _ => {
                self.stage = Stage::Running { since: 0 };
                true // here
            }
        }
    }

    // expect: proved
    fn compared(&mut self) -> bool {
        let new = self.stage == Stage::New;
        if new {
            self.stage = Stage::Running { since: 0 };
        }
        new
    }
}
