use lucid_checker::conform::events;
use std::{fs, path::PathBuf, process::Command};

const MODEL: &str = include_str!("../../../examples/bank.lucid");
const BANK: &str = include_str!("../../../examples/attached/Bank.java");
const RUN: &str = include_str!("../../../examples/attached/RunBank.java");
const CFG: &str = include_str!("../../../examples/attached/bank.attach.yaml");

struct Fixture(PathBuf);
impl Fixture {
    fn new(tag: &str) -> Self {
        let p =
            Self(std::env::temp_dir().join(format!("lucid-runtime-{tag}-{}", std::process::id())));
        fs::create_dir(&p.0).unwrap();
        fs::create_dir(p.0.join("attached")).unwrap();
        p.write("model.lucid", MODEL);
        p.write("bank.attach.yaml", CFG);
        p.write("attached/Bank.java", BANK);
        p
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }
    fn run(&self, cmd: &str, args: &[&str], status: i32) -> std::process::Output {
        let out = Command::new(cmd)
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(status), "{args:?} {out:?}");
        out
    }
    fn stage(&self, out: &str, actor: &str, status: i32) {
        self.run(
            env!("CARGO_BIN_EXE_lucid"),
            &[
                "instrument",
                "model.lucid",
                "--attach",
                "bank.attach.yaml",
                "--impl",
                "Bank",
                "--action",
                "Teller.transfer",
                "--actor-id",
                actor,
                "-o",
                out,
            ],
            status,
        );
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn instrumented_bank_records_only_commits() {
    let jdk = Command::new("javac")
        .args(["-J-Xmx128m", "-version"])
        .output()
        .is_ok();
    for buggy in [false, true] {
        let p = Fixture::new("bank");
        let source = if buggy {
            BANK.replace("+= 10", "+= 9")
        } else {
            BANK.to_string()
        };
        p.write("attached/Bank.java", &source);
        p.stage("Bank.java", "teller", 0);
        let code = fs::read_to_string(p.0.join("Bank.java")).unwrap();
        assert_eq!(code.matches("System.err.println").count(), 1);
        assert!(code.contains(" + teller + "));
        assert!(code.contains(" + this.alice + "));
        assert!(code.contains(" + this.bob + "));
        assert!(code.find("this.bob +=").unwrap() < code.find("System.err").unwrap());
        assert_eq!(
            fs::read_to_string(p.0.join("attached/Bank.java")).unwrap(),
            source
        );
        if jdk {
            p.write("RunBank.java", RUN);
            // Keep both JVM reservations within the mutation runner's address space.
            p.run(
                "javac",
                &[
                    "-J-Xmx128m",
                    "-J-XX:+UseSerialGC",
                    "-J-XX:CompressedClassSpaceSize=64m",
                    "Bank.java",
                    "RunBank.java",
                ],
                0,
            );
            let log = String::from_utf8(
                p.run(
                    "java",
                    &[
                        "-Xmx64m",
                        "-XX:+UseSerialGC",
                        "-XX:CompressedClassSpaceSize=64m",
                        "-cp",
                        ".",
                        "RunBank",
                    ],
                    0,
                )
                .stderr,
            )
            .unwrap();
            let events = events::scan(0, &log).unwrap();
            assert_eq!(events.len(), 3);
            assert_eq!(events[1].actor.as_deref(), Some("Teller"));
            assert_eq!(
                events[1].id,
                Some(lucid_checker::conform::jsonv::Json::Int(2))
            );
            p.write("log", &log);
            p.run(
                env!("CARGO_BIN_EXE_lucid"),
                &["verify", "model.lucid", "log"],
                i32::from(buggy),
            );
        }
    }
}

#[test]
fn refuse_overwrites_and_unsupported_commits() {
    let p = Fixture::new("reject");
    for file in ["attached/Bank.java", "bank.attach.yaml", "model.lucid"] {
        p.stage(file, "teller", 2);
    }
    for id in ["id()", "x;f", "nested.name"] {
        p.stage("copy.java", id, 2);
    }
    assert_eq!(
        fs::read_to_string(p.0.join("attached/Bank.java")).unwrap(),
        BANK
    );
    p.write(
        "attached/Bank.java",
        &BANK.replace("return true", "return false"),
    );
    p.stage("copy.java", "teller", 2);
    assert!(!p.0.join("copy.java").exists());
    let args = [
        "instrument",
        "model.lucid",
        "--impl",
        "Bank",
        "--action",
        "Teller.transfer",
        "-o",
        "copy.java",
    ];
    let cli = env!("CARGO_BIN_EXE_lucid");
    p.run(cli, &args, 2);
    p.write("attached/Bank.java", BANK);
    let header = CFG.lines().map(|l| format!("# {l}\n")).collect::<String>();
    p.write(
        "model.lucid",
        &format!("# @lucid.attach\n{header}# @lucid.end\n{MODEL}"),
    );
    p.run(cli, &args, 2);
    let mut valid = args.to_vec();
    valid.extend(["--actor-id", "teller"]);
    p.run(cli, &valid, 0);
    valid[1] = "Bank.java";
    assert!(p.run(cli, &valid, 2).stderr.starts_with(b"usage:"));
    p.run(
        cli,
        &[
            "instrument",
            "model.lucid",
            "--attach",
            "bank.attach.yaml",
            "--write",
        ],
        2,
    );
    p.run(
        cli,
        &["instrument", "model.lucid", "--attach", "bank.attach.yaml"],
        2,
    );
    p.write(
        "model.lucid",
        &format!(
            "# @lucid.attach\n{header}# @lucid.end\n{}",
            MODEL.replace(" count 2", "")
        ),
    );
    let mut single_args = args;
    single_args[7] = "single.java";
    p.run(cli, &single_args, 0);
    let single = fs::read_to_string(p.0.join("single.java")).unwrap();
    assert!(!single.contains(" + teller + "));
    assert!(single.contains("Teller"));
}
