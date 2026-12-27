use requestmerge::cluster::DEFAULT_THRESHOLD;
use requestmerge::eval::run_eval;
use requestmerge::merge::analyze;
use requestmerge::model::ingest;
use requestmerge::report::{html_report, json_report, markdown_report, text_report};
use requestmerge::sample::SAMPLE_CSV;
use std::process::ExitCode;

fn usage() -> &'static str {
    "requestmerge merges duplicate feature requests into canonical ones.\n\
     \n\
     Usage:\n\
       requestmerge demo\n\
       requestmerge eval\n\
       requestmerge analyze --input <file.csv|file.json> [--format text|markdown|html|json] [--threshold 0.32] [--out <dir>]\n\
     \n\
     Exit codes: 0 ok, 1 evaluation failure, 2 refused input or bad flags."
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("demo") => {
            let ingested = ingest(SAMPLE_CSV).expect("sample parses");
            let analysis = analyze(&ingested.requests, ingested.redactions, DEFAULT_THRESHOLD);
            print!("{}", text_report(&analysis));
            ExitCode::from(0)
        }
        Some("eval") => {
            let gates = run_eval();
            let mut failed = 0;
            for gate in &gates {
                println!(
                    "{} {} ({})",
                    if gate.passed { "pass" } else { "FAIL" },
                    gate.name,
                    gate.detail
                );
                if !gate.passed {
                    failed += 1;
                }
            }
            println!("{} of {} gates passed", gates.len() - failed, gates.len());
            ExitCode::from(if failed == 0 { 0 } else { 1 })
        }
        Some("analyze") => analyze_command(&args[1..]),
        _ => {
            println!("{}", usage());
            ExitCode::from(2)
        }
    }
}

fn analyze_command(args: &[String]) -> ExitCode {
    let mut input: Option<String> = None;
    let mut format = "text".to_string();
    let mut threshold = DEFAULT_THRESHOLD;
    let mut out_dir: Option<String> = None;
    let mut flags = args.iter();
    while let Some(flag) = flags.next() {
        let value = match flags.next() {
            Some(v) if !v.is_empty() && !v.starts_with("--") => v,
            _ => {
                eprintln!("{} needs a value", flag);
                return ExitCode::from(2);
            }
        };
        match flag.as_str() {
            "--input" => input = Some(value.clone()),
            "--out" => out_dir = Some(value.clone()),
            "--format" => match value.as_str() {
                "text" | "json" | "markdown" | "md" | "html" => format = value.clone(),
                other => {
                    eprintln!("unknown format {}", other);
                    return ExitCode::from(2);
                }
            },
            "--threshold" => match value.parse::<f64>() {
                Ok(v) if (0.0..=1.0).contains(&v) => threshold = v,
                _ => {
                    eprintln!("threshold must be a number between 0 and 1");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("unknown flag {}", other);
                return ExitCode::from(2);
            }
        }
    }
    let path = match input {
        Some(p) => p,
        None => {
            eprintln!("analyze needs --input <file>");
            return ExitCode::from(2);
        }
    };
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("cannot read {}: {}", path, e);
            return ExitCode::from(2);
        }
    };
    let ingested = match ingest(&content) {
        Ok(v) => v,
        Err(problems) => {
            eprintln!("input refused:");
            for problem in &problems {
                eprintln!("  - {}", problem);
            }
            return ExitCode::from(2);
        }
    };
    let analysis = analyze(&ingested.requests, ingested.redactions, threshold);
    if let Some(dir) = out_dir {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("cannot create {}: {}", dir, e);
            return ExitCode::from(2);
        }
        let files = [
            ("merged.md", markdown_report(&analysis)),
            ("merged.html", html_report(&analysis)),
            ("merged.json", json_report(&analysis)),
        ];
        for (name, body) in files {
            let target = format!("{}/{}", dir.trim_end_matches('/'), name);
            if let Err(e) = std::fs::write(&target, body) {
                eprintln!("cannot write {}: {}", target, e);
                return ExitCode::from(2);
            }
            println!("wrote {}", target);
        }
        return ExitCode::from(0);
    }
    match format.as_str() {
        "text" => print!("{}", text_report(&analysis)),
        "markdown" | "md" => print!("{}", markdown_report(&analysis)),
        "html" => print!("{}", html_report(&analysis)),
        "json" => print!("{}", json_report(&analysis)),
        other => {
            eprintln!("unknown format {}", other);
            return ExitCode::from(2);
        }
    }
    ExitCode::from(0)
}
