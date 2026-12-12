use super::{fs, run, success};
use std::path::Path;

fn review(root: &Path) -> Vec<serde_json::Value> {
    fs::write(
        root.join("letter.png"),
        include_bytes!("../../../../crates/scanna/assets/sample.png"),
    )
    .unwrap();
    let result = run(
        root,
        &[
            "read",
            "letter.png",
            "--book-spread",
            "--rotate",
            "90",
            "--review",
        ],
        b"",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let records: Vec<serde_json::Value> = std::str::from_utf8(&result.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["page"], 1);
    assert_eq!(records[1]["page"], 2);
    assert_eq!(records[1]["text"], "");
    assert_ne!(records[0]["fingerprint"], records[1]["fingerprint"]);
    records
}

fn save(root: &Path, records: &[serde_json::Value]) {
    let lines = records
        .iter()
        .map(serde_json::Value::to_string)
        .collect::<Vec<_>>()
        .join("\r\n");
    fs::write(root.join("edits.jsonl"), format!("\u{feff}{lines}\r\n")).unwrap();
}

#[test]
fn the_edited_record_updates_only_its_output_view() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut records = review(root);
    let revised = records[0]["text"]
        .as_str()
        .unwrap()
        .replace("42871", "90210");
    assert!(revised.contains("90210"));
    records[0]["text"] = revised.clone().into();
    save(root, &records);
    let mut args = vec![
        "convert",
        "letter.png",
        "--book-spread",
        "--rotate",
        "90",
        "--ocr-edits",
        "edits.jsonl",
        "-o",
    ];
    args.push("corrected.txt");
    success(root, &args, b"");
    assert_eq!(
        fs::read_to_string(root.join("corrected.txt")).unwrap(),
        format!("{revised}\n\x0c\n\n")
    );
    args.pop();
    args.extend(["corrected.pdf", "--ocr"]);
    success(root, &args, b"");
    let pdf = lopdf::Document::load(root.join("corrected.pdf")).unwrap();
    assert_eq!(pdf.get_pages().len(), 2);
    let text = pdf.extract_text(&[1]).unwrap();
    assert!(text.contains("90210") && !text.contains("42871"), "{text}");
    assert!(!pdf.extract_text(&[2]).unwrap().contains("90210"));
    assert_eq!(
        fs::read(root.join("letter.png")).unwrap(),
        include_bytes!("../../../../crates/scanna/assets/sample.png")
    );
}

#[test]
fn invalid_or_reordered_corrections_never_replace_a_document() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let records = review(root);
    let old = root.join("original.txt");
    fs::write(&old, "keep").unwrap();
    let args = [
        "convert",
        "letter.png",
        "--book-spread",
        "--rotate",
        "90",
        "--ocr-edits",
        "edits.jsonl",
        "-o",
        "original.txt",
    ];
    let mut changed = records.clone();
    changed[0]["text"] = "Unauthorised extra line".into();
    let mut wrong_last = records.clone();
    wrong_last[0]["text"] = records[0]["text"]
        .as_str()
        .unwrap()
        .replace("42871", "90210")
        .into();
    wrong_last[1]["fingerprint"] = records[0]["fingerprint"].clone();
    let mut extra = records.clone();
    extra.push(records[1].clone());
    for invalid in [
        changed,
        wrong_last,
        extra,
        records[..1].to_vec(),
        records.iter().rev().cloned().collect(),
    ] {
        save(root, &invalid);
        assert!(!run(root, &args, b"").status.success());
        assert_eq!(fs::read_to_string(&old).unwrap(), "keep");
        assert_eq!(root.read_dir().unwrap().count(), 3);
    }
    save(root, &records);
    let mut wrong_turn = args;
    wrong_turn[4] = "270";
    assert!(!run(root, &wrong_turn, b"").status.success());
    assert_eq!(fs::read_to_string(&old).unwrap(), "keep");
    let mut image_only = args;
    image_only[8] = "out.pdf";
    assert!(!run(root, &image_only, b"").status.success());
    assert!(!root.join("out.pdf").exists());
    let conflict = run(root, &["read", "letter.png", "--json", "--review"], b"");
    assert!(!conflict.status.success() && conflict.stdout.is_empty());
}

#[test]
fn spacing_corrections_survive_export_and_an_ambiguous_revision_preserves_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut records = review(root);
    let revised = records[0]["text"]
        .as_str()
        .unwrap()
        .replace("Scanna", "Scan na")
        .replace("Document number 42871", "Documentnumber 90210")
        .replace("quick brown", "quickb rown");
    records[0]["text"] = revised.clone().into();
    save(root, &records);
    let args = [
        "convert",
        "letter.png",
        "--book-spread",
        "--rotate",
        "90",
        "--ocr-edits",
        "edits.jsonl",
        "--ocr",
        "-o",
        "spacing.pdf",
    ];
    success(root, &args, b"");
    let path = root.join("spacing.pdf");
    let pdf = lopdf::Document::load(&path).unwrap();
    let first = pdf.extract_text(&[1]).unwrap();
    assert!(first.contains("Documentnumber") && first.contains("90210"));
    assert!(first.contains("quickb") && first.contains("rown"));
    assert!(pdf.extract_text(&[2]).unwrap().trim().is_empty());
    let saved = fs::read(&path).unwrap();
    records[0]["text"] = revised.replace("quickb rown", "new").into();
    save(root, &records);
    let rejected = run(root, &args, b"");
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("Line 4."));
    assert_eq!(fs::read(path).unwrap(), saved);
}
