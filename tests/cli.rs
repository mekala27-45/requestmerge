use std::process::Command;

fn analyze() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_requestmerge"));
    command.args(["analyze", "--input", "examples/requests.csv"]);
    command
}

#[test]
fn incomplete_flags_fail_without_printing_a_report() {
    for flag in ["--input", "--format", "--threshold", "--out"] {
        for args in [vec![flag], vec![flag, ""], vec![flag, "--format", "json"]] {
            let result = analyze().args(&args).output().unwrap();
            assert_eq!(result.status.code(), Some(2), "{args:?}");
            assert!(result.stdout.is_empty(), "{args:?}");
            assert!(String::from_utf8_lossy(&result.stderr).contains(flag));
        }
    }
}

#[test]
fn invalid_format_cannot_be_silently_ignored_in_export_mode() {
    let dir = std::env::temp_dir().join(format!("requestmerge-refusal-{}", std::process::id()));
    assert!(!dir.exists());
    let result = analyze()
        .args(["--format", "invalid", "--out"])
        .arg(&dir)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(!dir.exists());
}

#[test]
fn threshold_and_output_format_can_precede_input() {
    let result = Command::new(env!("CARGO_BIN_EXE_requestmerge"))
        .args([
            "analyze", "--format", "json", "--threshold", "0.32", "--input", "examples/requests.json",
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains("canonical_requests"));
}
