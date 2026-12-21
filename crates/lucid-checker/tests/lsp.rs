use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, Read, Write},
    process::{Command, Stdio},
};
use url::Url;

fn session(init: Value, messages: Vec<Value>) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lucid"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let start = [
        json!({"id":0,"method":"initialize","params":init}),
        json!({"method":"initialized","params":{}}),
    ];
    let stop = [
        json!({"id":99,"method":"shutdown"}),
        json!({"method":"exit"}),
    ];
    for mut msg in start.into_iter().chain(messages).chain(stop) {
        msg["jsonrpc"] = json!("2.0");
        let body = msg.to_string();
        write!(input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let mut bytes = out.stdout.as_slice();
    let mut replies = Vec::<Value>::new();
    while !bytes.is_empty() {
        let mut line = String::new();
        bytes.read_line(&mut line).unwrap();
        let n = line
            .trim()
            .strip_prefix("Content-Length: ")
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert_eq!(bytes.read_line(&mut line).unwrap(), 2);
        let mut buf = vec![0; n];
        bytes.read_exact(&mut buf).unwrap();
        replies.push(serde_json::from_slice(&buf).unwrap());
    }
    assert_eq!(replies.pop().unwrap()["id"], 99);
    let capabilities = replies.remove(0)["result"]["capabilities"].clone();
    assert_eq!(capabilities["definitionProvider"], true);
    assert_eq!(capabilities["textDocumentSync"]["change"], 1);
    assert_eq!(
        capabilities["semanticTokensProvider"]["legend"]["tokenTypes"][0],
        "decorator"
    );
    replies
}
fn open(uri: &str, text: &str) -> Value {
    json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text,"version":1,"languageId":"lucid"}}})
}
fn request(uri: &str, id: i32, kind: &str, line: usize, col: usize) -> Value {
    json!({"method":format!("textDocument/{kind}"),"id":id,"params":{"textDocument":{"uri":uri},"position":{"line":line,"character":col}}})
}
#[test]
fn editing() {
    let uri = "untitled:demo";
    let other = "untitled:second";
    let replies = session(
        json!({}),
        vec![
            open(uri, "model \"😀\"\r\n@bi"),
            request(uri, 1, "completion", 1, 3),
            open(other, "@1\nmodel \"😀\""),
            request(other, 2, "semanticTokens/full", 0, 0),
            json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":"@ignore\nvar a: 0..1 = 0"}]}}),
            request(uri, 3, "semanticTokens/full", 0, 0),
            request(uri, 4, "completion", 0, 42),
            open("untitled:third", "expect \"😀\": always missing"),
            json!({"method":"textDocument/didClose","params":{"textDocument":{"uri":uri}}}),
            request(uri, 5, "completion", 0, 1),
            request(other, 6, "completion", 0, 1),
        ],
    );
    assert_eq!(replies.len(), 11);
    assert_eq!(replies[0]["method"], "textDocument/publishDiagnostics");
    assert_eq!(replies[0]["params"]["diagnostics"][0]["severity"], 1);
    assert_eq!(replies[1]["result"], json!([{"label":"bind","kind":14}]));
    assert_eq!(
        replies[3]["result"]["data"],
        json!([0, 0, 1, 0, 0, 0, 1, 1, 3, 0, 1, 0, 5, 1, 0, 0, 6, 4, 2, 0])
    );
    assert_eq!(replies[4]["params"]["diagnostics"], json!([]));
    assert_eq!(replies[5]["result"]["data"][2], 7);
    assert_eq!(replies[6]["result"], json!([]));
    assert_eq!(
        replies[7]["params"]["diagnostics"][0]["range"]["start"]["character"],
        20
    );
    assert_eq!(replies[8]["params"]["diagnostics"], json!([]));
    assert_eq!(replies[9]["error"]["code"], -32601);
    assert_eq!(replies[10]["result"].as_array().unwrap().len(), 7);
}

#[test]
fn workspace_navigation() {
    let dir = std::env::temp_dir().join(format!("lucid lsp {}", std::process::id()));
    let root = dir.join("work");
    fs::create_dir_all(root.join("models")).unwrap();
    let url = |path: &std::path::Path| Url::from_file_path(path).unwrap().to_string();
    let uri = url(&root.join("models/demo.lucid"));
    let java = root.join("Bank.java");
    fs::write(
        &java,
        "class Bank {\n /*😀*/ void pay() {}\n void other() {}\n}",
    )
    .unwrap();
    fs::write(root.join("Copy.java"), "class Bank {}").unwrap();
    fs::write(dir.join("outside.java"), "class Bank {}").unwrap();
    let src="@location(\"../Bank.java\")\nmodel \"Bank\"\naction other:\n    when true\nactor Worker:\n    @bind(\"pay\")\n    action submit:\n        when true";
    let go = |id, l, c| request(&uri, id, "definition", l, c);
    let mut messages = vec![
        open(&uri, src),
        go(1, 5, 8),
        go(2, 2, 9),
        go(3, 7, 10),
        go(4, 6, 12),
    ];
    for (i, path) in [
        "./../missing.java",
        "..",
        "../../outside.java",
        "/outside.java",
    ]
    .iter()
    .enumerate()
    {
        let new = src.replace("../Bank.java", path);
        messages.push(json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":i+2},"contentChanges":[{"text":new}]}}));
        messages.push(go(5 + i as i32, 5, 7));
    }
    let replies = session(
        json!({"workspaceFolders":[{"name":"demo","uri":url(&root)}]}),
        messages,
    );
    assert_eq!(replies[1]["result"]["uri"], url(&java), "{replies:?}");
    assert_eq!(
        replies[1]["result"]["range"],
        json!({"start":{"line":1,"character":13},"end":{"line":1,"character":16}})
    );
    assert_eq!(replies[2]["result"]["range"]["start"]["line"], 2);
    assert!(replies[3]["result"].is_null());
    assert_eq!(replies[4]["result"], replies[1]["result"]);
    let partial = r#"model "Bank"
action unrelated:
    when true
@location("missing")
actor Unfinished:
    action pending:
        when true
actor Teller:
    action unmapped:
        when true
    @bind("../Bank.java","Bank.pay")
    action submit:
        when true"#;
    let jumps = session(
        json!({"rootUri":url(&root)}),
        vec![open(&uri, partial), go(1, 10, 8), go(2, 11, 12)],
    );
    assert_eq!(jumps[1]["result"], replies[1]["result"]);
    assert_eq!(jumps[2]["result"], replies[1]["result"]);
    for (i, err) in [
        "no matching",
        "ambiguous host",
        "outside workspace",
        "relative paths",
    ]
    .iter()
    .enumerate()
    {
        let reply = &replies[6 + i * 2];
        assert_eq!(reply["error"]["code"], -32803, "{reply}");
        assert!(
            reply["error"]["message"].as_str().unwrap().contains(err),
            "{reply}"
        );
    }
    assert_eq!(
        session(json!({}), vec![open(&uri, src), go(1, 5, 8)])[1]["result"],
        Value::Null
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("outside.java"), root.join("link.java")).unwrap();
        let linked = src.replace("Bank.java", "link.java");
        let replies = session(
            json!({"rootUri":url(&root)}),
            vec![open(&uri, &linked), go(1, 5, 7)],
        );
        assert!(replies[1]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("symlinks"));
    }
    fs::remove_dir_all(dir).unwrap();
}
