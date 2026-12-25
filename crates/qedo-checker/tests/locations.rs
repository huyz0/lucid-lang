use qedo_checker::conform::native::locations;
use std::{fs, process::Command};
#[test]
fn resolve_files_roots_and_packages() {
    let dir = std::env::temp_dir().join(format!("qedo-locations-{}", std::process::id()));
    fs::create_dir_all(dir.join("src/lib")).unwrap();
    fs::create_dir_all(dir.join("src/build")).unwrap();
    fs::create_dir_all(dir.join("my-lib")).unwrap();
    let model = dir.join("demo.qed");
    for (name, body) in [
        (
            "src/A.java",
            "@Deprecated @Flag(value=Mode.A) package demo /* avoid.fake */ .a; class A {}",
        ),
        ("src/lib/B.kt", "package demo.a\nclass B\n"),
        ("src/lib/C.go", "package lib\n"),
        ("src/lib/D.ts", "export class D {}"),
        ("src/lib/E.rs", "struct E;"),
        ("my-lib/G.ts", "export class G {}"),
        ("src/build/I.java", "package demo.a;"),
        ("src/F.java", "// package demo.a;\nclass F {}"),
        ("src/ignored.qed", ""),
        ("other.kt", "package z\nclass Other\n"),
    ] {
        fs::write(dir.join(name), body).unwrap();
    }
    let resolve = |s: &str| {
        let parsed = qedo_core::parse(s);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        locations(&model, &parsed.model)
    };
    let src="@location(\"src\")\n@location(\"src/A.java\")\n@location(\"other.kt\")\nmodel \"M\"\n@location(\"lib\")\nactor Worker:\n    @location(\"C.go\")\n    action run:\n        when true\n";
    let found = resolve(src).unwrap();
    let lists = found
        .values()
        .map(|files| {
            files
                .iter()
                .map(|p| p.file_name().unwrap().to_str().unwrap())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        lists[0],
        ["other.kt", "A.java", "F.java", "B.kt", "C.go", "D.ts", "E.rs"]
    );
    assert_eq!(lists[1], ["B.kt", "C.go", "D.ts", "E.rs"]);
    assert_eq!(lists[2], ["C.go"]);
    for (tag, count) in [
        (r#"package="demo.a""#, 2),
        (r#""src",package="lib""#, 3),
        (r#"package="my-lib""#, 1),
        (r#""src/A.java""#, 1),
    ] {
        let files = resolve(&format!("@location({tag})\nmodel \"M\"")).unwrap();
        assert_eq!(files.values().next().unwrap().len(), count);
    }
    let inherited=resolve("@location(\"src/A.java\",package=\"demo.a\")\nmodel \"M\"\n@location(\"lib\")\naction act:\n    when true").unwrap();
    assert_eq!(inherited.len(), 2);
    assert_eq!(inherited.values().last().unwrap().len(), 1);
    assert!(inherited.values().last().unwrap()[0].ends_with("B.kt"));
    for (tag, error) in [
        (r#""absent""#, "no matching"),
        (r#"package="x..y""#, "invalid package"),
        (r#"package="gone""#, "no matching"),
        (r#"url="http://local""#, "service URLs"),
        (r#""src/ignored.qed""#, "no matching"),
    ] {
        assert!(resolve(&format!("@location({tag})\nmodel \"M\""))
            .unwrap_err()
            .contains(error));
    }
    assert!(resolve("model \"M\"").unwrap_err().contains("no @location"));
    let cli = || {
        Command::new(env!("CARGO_BIN_EXE_qedo"))
            .current_dir(&dir)
            .args(["locations", "demo.qed"])
            .output()
            .unwrap()
    };
    fs::write(&model, src).unwrap();
    let out = cli();
    assert!(out.status.success(), "{out:?}");
    let output = String::from_utf8(out.stdout).unwrap();
    assert!(output.lines().last().unwrap().starts_with("demo.qed:8 "));
    fs::write(&model, "@location(\"missing\")\nmodel \"M\"").unwrap();
    assert!(String::from_utf8(cli().stderr)
        .unwrap()
        .contains("no matching source"));
    fs::remove_dir_all(dir).unwrap();
}
