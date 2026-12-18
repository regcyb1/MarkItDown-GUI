use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(rel)
}

fn docdrop() -> Command {
    Command::cargo_bin("docdrop").unwrap()
}

#[test]
fn stdout_mode_prints_markdown() {
    let out = docdrop()
        .arg(fixture("csv/sample.csv"))
        .arg("--stdout")
        .assert()
        .success()
        .get_output()
        .clone();
    assert!(String::from_utf8_lossy(&out.stdout).contains("| Apple |"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Converted 1, failed 0."));
}

#[test]
fn writes_next_to_original() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("notes.html");
    fs::copy(fixture("html/sample.html"), &src).unwrap();
    docdrop().arg(&src).assert().success();
    let md = fs::read_to_string(dir.path().join("notes.md")).unwrap();
    assert!(md.contains("# Pancakes"));
}

#[test]
fn folder_recursive_into_output_dir() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    fs::create_dir(src.path().join("sub")).unwrap();
    fs::copy(fixture("docx/sample.docx"), src.path().join("a.docx")).unwrap();
    fs::copy(fixture("xlsx/sample.xlsx"), src.path().join("sub/b.xlsx")).unwrap();
    fs::write(src.path().join("old.md"), "ignored").unwrap();
    fs::write(src.path().join("song.mp3"), "ignored").unwrap();
    docdrop()
        .arg(src.path())
        .args(["-o"])
        .arg(out.path())
        .args(["--backend", "native"])
        .assert()
        .success();
    assert!(fs::read_to_string(out.path().join("a.md"))
        .unwrap()
        .contains("Garden Club"));
    assert!(fs::read_to_string(out.path().join("sub/b.md"))
        .unwrap()
        .contains("Banana"));
    assert!(!out.path().join("old.md").exists());
    assert!(!out.path().join("song.md").exists());
}

#[test]
fn failure_sets_exit_code_and_summary() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("broken.docx");
    fs::write(&bad, "not really a docx").unwrap();
    let out = docdrop()
        .arg(fixture("csv/sample.csv"))
        .arg(&bad)
        .args(["--backend", "native", "-o"])
        .arg(dir.path())
        .assert()
        .code(1)
        .get_output()
        .clone();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("Converted 1, failed 1."), "{err}");
    assert!(err.contains("broken.docx"), "{err}");
}

#[test]
fn missing_input_is_friendly_error() {
    let out = docdrop()
        .arg("no/such/file.docx")
        .assert()
        .code(1)
        .get_output()
        .clone();
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not exist"));
}

#[test]
fn refuses_to_overwrite_markdown_input() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("readme.md");
    fs::write(&src, "# keep me").unwrap();
    docdrop().arg(&src).assert().code(1);
    assert_eq!(fs::read_to_string(&src).unwrap(), "# keep me");
}

#[test]
fn watch_converts_new_file() {
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let mut child = start_watch(dir.path(), &[]);
    fs::copy(fixture("csv/sample.csv"), dir.path().join("drop.csv")).unwrap();
    let md = dir.path().join("drop.md");
    let start = Instant::now();
    while !md.exists() && start.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(300)); // let the write finish
    let _ = child.kill();
    let _ = child.wait();
    assert!(fs::read_to_string(&md).unwrap().contains("| Apple |"));
    // Our own output must not be re-converted into drop.md.md or similar.
    assert!(!dir.path().join("drop.md.md").exists());
}

#[cfg(unix)]
#[test]
fn symlinked_output_never_overwrites_input() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("notes.csv");
    fs::copy(fixture("csv/sample.csv"), &src).unwrap();
    std::os::unix::fs::symlink(&src, dir.path().join("notes.md")).unwrap();
    docdrop()
        .arg(&src)
        .args(["--backend", "native"])
        .assert()
        .code(1);
    assert_eq!(
        fs::read(&src).unwrap(),
        fs::read(fixture("csv/sample.csv")).unwrap()
    );
}

#[test]
fn no_ocr_flag_skips_image_text() {
    let out = docdrop()
        .arg(fixture("png/scan.png"))
        .args(["--stdout", "--no-ocr"])
        .assert()
        .success()
        .get_output()
        .clone();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "ImageSize: 1000x300\n"
    );
}

#[test]
fn blank_result_is_reported_not_written() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("scanned.pdf");
    std::fs::copy(fixture("pdf/scanned.pdf"), &src).unwrap();
    let out = docdrop()
        .arg(&src)
        .args(["--no-ocr", "--backend", "native"])
        .assert()
        .failure()
        .get_output()
        .clone();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("no text found, nothing written"), "{err}");
    assert!(!dir.path().join("scanned.md").exists());
}

#[test]
fn watch_skips_blank_results() {
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let mut child = start_watch(dir.path(), &["--no-ocr", "--backend", "native"]);
    fs::copy(fixture("pdf/scanned.pdf"), dir.path().join("scanned.pdf")).unwrap();
    fs::copy(fixture("csv/sample.csv"), dir.path().join("drop.csv")).unwrap();
    // drop.md appearing means the watcher has handled both files.
    let md = dir.path().join("drop.md");
    let start = Instant::now();
    while !md.exists() && start.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(500));
    let _ = child.kill();
    let _ = child.wait();
    assert!(md.exists());
    assert!(!dir.path().join("scanned.md").exists());
}

/// Start `docdrop watch DIR ARGS…` and return once it reports it is watching
/// (a fixed sleep is flaky: a freshly built binary can be slow to launch).
fn start_watch(dir: &Path, args: &[&str]) -> std::process::Child {
    use std::io::{BufRead, BufReader};
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("docdrop"))
        .arg("watch")
        .arg(dir)
        .args(args)
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let stderr = child.stderr.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if line.starts_with("Watching ") {
                let _ = tx.send(());
            } // keep draining so the child never blocks on a full pipe
        }
    });
    rx.recv_timeout(std::time::Duration::from_secs(60))
        .expect("watcher did not start");
    std::thread::sleep(std::time::Duration::from_millis(300)); // OS event stream warm-up
    child
}

#[test]
fn mcp_server_converts_a_file() {
    use std::io::{BufRead, BufReader, Write};
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("docdrop"))
        .arg("mcp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let csv = fixture("csv/sample.csv");
    let call = serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
        "params":{"name":"convert_to_markdown","arguments":{"uri": format!("file://{}", csv.display())}}});
    let mut stdin = child.stdin.take().unwrap();
    writeln!(
        stdin,
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
    )
    .unwrap();
    writeln!(
        stdin,
        r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
    )
    .unwrap();
    stdin.write_all(b"\xff\xfe not utf-8\n").unwrap(); // must not kill the server
    writeln!(stdin, "{call}").unwrap();
    drop(stdin); // EOF: server exits after answering
    let lines: Vec<serde_json::Value> = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
        .collect();
    assert!(child.wait().unwrap().success());
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[1]["error"]["code"], -32700);
    let text = lines[2]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("| Apple |"), "{text}");
}
