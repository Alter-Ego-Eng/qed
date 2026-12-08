//! `qed-bench speed`: how long each step of qed takes, per model: parse,
//! format check, gate, and generation for each profile that applies. Each
//! command runs `runs` times; the median wall-clock time is kept (the
//! first run warms the caches and is not counted). Times vary with the
//! machine, so results are compared on one machine (CI runs it on every
//! push and keeps the numbers in the job summary), never diffed.

use std::process::Command;
use std::time::Instant;

use serde_json::{Value, json};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The steps measured for a model: (name, qed arguments).
fn steps(model: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = vec![
        ("parse".into(), vec!["parse".into(), model.into()]),
        (
            "fmt".into(),
            vec!["fmt".into(), "--check".into(), model.into()],
        ),
        ("check".into(), vec!["check".into(), model.into()]),
    ];
    let profiles: &[&str] = if model.ends_with("shop.tuml") {
        &["local", "cloud"]
    } else if model.ends_with("pump.tuml") {
        &["embedded", "hardware", "wasm"]
    } else {
        &[]
    };
    for p in profiles {
        out.push((
            format!("gen {p}"),
            vec![
                "gen".into(),
                (*p).into(),
                "--model".into(),
                model.into(),
                "--check".into(),
            ],
        ));
    }
    out
}

fn time(qed: &str, args: &[String]) -> Result<f64> {
    let start = Instant::now();
    let out = Command::new(qed).args(args).output()?;
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    // `check` exits 1 on a rejected model: only a crash (2+) is an error.
    if out.status.code().is_none_or(|c| c > 1) {
        return Err(format!(
            "qed {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(ms)
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let m = v[v.len() / 2];
    (m * 10.0).round() / 10.0
}

pub fn run(qed: &str, models: &[String], runs: usize) -> Result<Value> {
    let mut rows = Vec::new();
    for m in models {
        for (step, args) in steps(m) {
            time(qed, &args)?; // warm-up
            let times = (0..runs.max(1))
                .map(|_| time(qed, &args))
                .collect::<Result<Vec<_>>>()?;
            rows.push(json!({"model": m, "step": step, "median ms": median(times)}));
        }
    }
    Ok(
        json!({"benchmark": "speed: median wall-clock time per qed step", "runs": runs, "steps": rows}),
    )
}

/// The results as a Markdown table (for the CI job summary).
pub fn markdown(results: &Value) -> String {
    let mut s = String::from("| Model | Step | Median (ms) |\n| --- | --- | ---: |\n");
    for r in results["steps"].as_array().into_iter().flatten() {
        s += &format!(
            "| {} | {} | {} |\n",
            r["model"].as_str().unwrap_or(""),
            r["step"].as_str().unwrap_or(""),
            r["median ms"]
        );
    }
    s
}
