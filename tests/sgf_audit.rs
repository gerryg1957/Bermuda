use anyhow::Result;
use bermuda::{database, project::Project};
use std::{fs, process::Command};

#[test]
fn compares_records_without_changing_project_or_sources() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let project = Project::new("test", temp.path().join("project"));
    let root = project.database_root();
    database::initialise(&root)?;
    let original = temp.path().join("original.sgf");
    fs::write(&original, "(;PB[Original];B[aa];W[bb])")?;
    project.importer()?.import_file("test", "1", &original)?;
    let db = database::metadata_path(&root);
    let before = fs::read(&db)?;
    let source = temp.path().join("sgfs");
    fs::create_dir_all(source.join("nested"))?;
    fs::write(
        source.join("present.SGF"),
        "(;PB[Other];B[aa](;W[bb])(;W[cc]))",
    )?;
    let games = "(;B[cc])(;SZ[9])(;C[copy];B[cc])(;B[aa];AB[bb])(;SZ[25])(;SZ[x])";
    let multi = source.join("nested/multi.sgf");
    fs::write(&multi, games)?;
    fs::write(source.join("bad.sgf"), "broken")?;
    fs::write(source.join("ignore.txt"), "broken")?;

    let mut command = Command::new(env!("CARGO_BIN_EXE_bermuda"));
    command.current_dir(temp.path()).args([
        "audit-sgf-dir",
        "project",
        "sgfs",
        "--report",
        "audit.jsonl",
    ]);
    let output = command.output()?;
    assert!(output.status.success(), "{:?}", output);
    assert!(String::from_utf8(output.stderr)?.contains("Examined"));
    let summary = String::from_utf8(output.stdout)?;
    for line in [
        "SGF files examined: 3",
        "Parsed 19×19 records: 3",
        "Non-19×19 records: 2",
        "Invalid records: 3",
        "Distinct 19×19 identities: 2",
        "Duplicate records: 1",
        "Distinct identities already present: 1",
        "Distinct identities absent: 1",
    ] {
        assert!(summary.lines().any(|s| s == line), "{summary}");
    }
    assert!(summary.contains("Elapsed:"));
    let report = fs::read_to_string(temp.path().join("audit.jsonl"))?;
    let rows = report
        .lines()
        .map(serde_json::from_str)
        .collect::<serde_json::Result<Vec<serde_json::Value>>>()?;
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0]["status"], "invalid");
    assert_eq!(rows[0]["path"], "sgfs/bad.sgf");
    assert_eq!(rows[1]["status"], "absent");
    assert_eq!(rows[1]["path"], "sgfs/nested/multi.sgf");
    assert_eq!(rows[1]["canonical_hash"], rows[2]["canonical_hash"]);
    assert_eq!(rows[2]["record"], 3);
    assert_eq!(rows[3]["record"], 4);
    assert!(!command.output()?.status.success());
    assert_eq!(fs::read_to_string(&multi)?, games);
    assert_eq!(fs::read(&db)?, before);
    assert!(!db.with_extension("sqlite3-wal").exists());
    assert!(!db.with_extension("sqlite3-shm").exists());
    Ok(())
}

#[test]
fn missing_project_is_never_initialised() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let project = Project::new("missing", temp.path().join("missing"));
    assert!(bermuda::sgf_audit::run(&project, temp.path(), |_| {}, |_| Ok(())).is_err());
    assert!(!project.root().exists());
    Ok(())
}

#[test]
fn inventory_includes_present_and_duplicate_occurrences_with_or_without_report() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let project = Project::new("test", temp.path().join("project"));
    database::initialise(&project.database_root())?;
    let source = temp.path().join("sgfs");
    fs::create_dir(&source)?;
    let original = source.join("a.sgf");
    let game = "(;B[aa])";
    fs::write(&original, game)?;
    project.importer()?.import_file("test", "1", &original)?;
    fs::write(
        source.join("b.sgf"),
        "(;SZ[9])(;PB[copy];B[aa])(;SZ[x])(;B[cc])(;B[cc])",
    )?;
    let hash = |sgf: &str| -> Result<String> {
        let collection = bermuda::parse_collection(sgf.as_bytes())?;
        bermuda::canonical::canonical_hash_hex(&bermuda::extract_main_variation(&collection)?)
    };
    let present = hash(game)?;
    let absent = hash("(;B[cc])")?;
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_bermuda"))
            .current_dir(temp.path())
            .args(["audit-sgf-dir", "project", "sgfs"])
            .args(args)
            .output()
    };
    let output = run(&["--inventory", "all.jsonl"])?;
    assert!(output.status.success(), "{output:?}");
    let inventory = fs::read_to_string(temp.path().join("all.jsonl"))?;
    let rows = inventory
        .lines()
        .map(serde_json::from_str)
        .collect::<serde_json::Result<Vec<serde_json::Value>>>()?;
    assert_eq!(
        rows,
        vec![
            serde_json::json!({"canonical_hash": present, "path": "sgfs/a.sgf", "record": 1}),
            serde_json::json!({"canonical_hash": present, "path": "sgfs/b.sgf", "record": 2}),
            serde_json::json!({"canonical_hash": absent, "path": "sgfs/b.sgf", "record": 4}),
            serde_json::json!({"canonical_hash": absent, "path": "sgfs/b.sgf", "record": 5}),
        ]
    );
    assert!(run(&["--report", "report.jsonl"])?.status.success());
    assert!(
        run(&["--inventory", "both.jsonl", "--report", "second.jsonl"])?
            .status
            .success()
    );
    let read = |name: &str| fs::read_to_string(temp.path().join(name));
    assert_eq!(read("both.jsonl")?, inventory);
    assert_eq!(read("second.jsonl")?, read("report.jsonl")?);
    assert!(!run(&["--inventory", "sgfs/a.sgf"])?.status.success());
    assert_eq!(read("sgfs/a.sgf")?, game);
    assert!(
        !run(&["--inventory", "same", "--report", "same"])?
            .status
            .success()
    );
    assert!(!temp.path().join("same").exists());
    Ok(())
}
