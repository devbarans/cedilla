//! `cedilla-train`: build, evaluate and benchmark Cedilla models.
//!
//! ```text
//! cedilla-train train --corpus tur_sentences.tsv --column 3 --out models/tr-v1.cdl
//! cedilla-train eval  --model models/tr-v1.cdl --corpus tur_sentences.tsv --column 3 --letters ocr
//! cedilla-train eval  --model models/tr-v1.cdl --corpus eval/documents-tr.txt --split all
//! cedilla-train bench --model models/tr-v1.cdl --corpus eval/documents-tr.txt
//! echo "Kirsehir'de yasiyor" | cedilla-train restore --model models/tr-v1.cdl
//! ```

mod corpus;
mod eval;
mod train;

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use cedilla::{Letters, Model, Restorer};

use crate::corpus::{read_lines, Sample, Split};

struct Args {
    command: String,
    corpus: Option<PathBuf>,
    column: Option<usize>,
    model: Option<PathBuf>,
    out: Option<PathBuf>,
    letters: Letters,
    split: Option<Split>,
    min_count: u32,
    min_confidence: f64,
    show_mistakes: bool,
}

fn parse() -> Result<Args, String> {
    let mut raw = std::env::args().skip(1);
    let command = raw.next().ok_or_else(usage)?;
    let mut args = Args {
        command,
        corpus: None,
        column: None,
        model: None,
        out: None,
        letters: Letters::ALL,
        split: None,
        min_count: 1,
        min_confidence: 0.6,
        show_mistakes: false,
    };
    while let Some(flag) = raw.next() {
        let mut value = || raw.next().ok_or_else(|| format!("missing value for {flag}"));
        match flag.as_str() {
            "--corpus" => args.corpus = Some(PathBuf::from(value()?)),
            "--column" => args.column = Some(value()?.parse().map_err(|_| "invalid --column")?),
            "--model" => args.model = Some(PathBuf::from(value()?)),
            "--out" => args.out = Some(PathBuf::from(value()?)),
            "--min-count" => args.min_count = value()?.parse().map_err(|_| "invalid --min-count")?,
            "--min-confidence" => args.min_confidence = value()?.parse().map_err(|_| "invalid --min-confidence")?,
            "--letters" => {
                args.letters = match value()?.as_str() {
                    "all" => Letters::ALL,
                    "ocr" => Letters::OCR,
                    other => return Err(format!("unknown --letters {other} (use all or ocr)")),
                }
            }
            "--split" => {
                args.split = Some(match value()?.as_str() {
                    "train" => Split::Train,
                    "test" => Split::Test,
                    "all" => Split::All,
                    other => return Err(format!("unknown --split {other}")),
                })
            }
            "--mistakes" => args.show_mistakes = true,
            other => return Err(format!("unknown option {other}\n{}", usage())),
        }
    }
    Ok(args)
}

fn usage() -> String {
    "usage: cedilla-train <train|eval|bench|restore> [--corpus FILE] [--column N] [--model FILE] \
     [--out FILE] [--letters all|ocr] [--split train|test|all] [--min-count N] \
     [--min-confidence F] [--mistakes]"
        .to_string()
}

fn load_model(args: &Args) -> Result<Restorer, String> {
    let path = args.model.as_ref().ok_or("--model is required")?;
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let model = Model::from_vec(bytes).map_err(|e| e.to_string())?;
    Ok(Restorer::new(model))
}

fn corpus(args: &Args, default_split: Split) -> Result<Vec<String>, String> {
    let path = args.corpus.as_ref().ok_or("--corpus is required")?;
    read_lines(path, args.column, args.split.unwrap_or(default_split)).map_err(|e| format!("{}: {e}", path.display()))
}

fn run_train(args: &Args) -> Result<(), String> {
    let out = args.out.as_ref().ok_or("--out is required")?;
    let started = Instant::now();
    let lines = corpus(args, Split::Train)?;
    let samples: Vec<Sample> = lines.iter().map(|line| Sample::new(line)).collect();
    eprintln!("loaded {} sentences in {:.1}s", samples.len(), started.elapsed().as_secs_f64());

    let options = train::Options { min_count: args.min_count, min_confidence: args.min_confidence };
    let (mut entries, report) = train::train(&samples, &options);
    let bytes = Model::write(&mut entries);
    std::fs::write(out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    eprintln!(
        "trained on {} positions: {} contexts, {:.2} MB, {:.1}s total -> {}",
        report.positions,
        entries.len(),
        bytes.len() as f64 / 1_000_000.0,
        started.elapsed().as_secs_f64(),
        out.display()
    );
    let _ = report.kept_per_shape;
    Ok(())
}

fn run_eval(args: &Args) -> Result<(), String> {
    let restorer = load_model(args)?;
    let sentences = corpus(args, Split::Test)?;
    let (score, mistakes) = eval::evaluate(&restorer, &sentences, args.letters);
    println!("sentences          {}", sentences.len());
    println!("ambiguous letters  {}", score.positions);
    println!("letter accuracy    {:.3}%  (unrestored: {:.3}%)", score.accuracy() * 100.0, score.baseline() * 100.0);
    println!(
        "word accuracy      {:.3}%  (unrestored: {:.3}%)  over {} words",
        score.word_accuracy() * 100.0,
        score.baseline_word_accuracy() * 100.0,
        score.words
    );
    println!("throughput         {:.1} M chars/s", score.chars_per_second() / 1_000_000.0);
    if args.show_mistakes {
        println!("\nsample mistakes (expected -> got):");
        for (expected, got) in mistakes {
            println!("  {expected} -> {got}");
        }
    }
    Ok(())
}

fn run_bench(args: &Args) -> Result<(), String> {
    let restorer = load_model(args)?;
    let sentences = corpus(args, Split::All)?;
    let text: String = sentences.iter().map(|s| eval::degrade(s, args.letters)).collect::<Vec<_>>().join("\n");
    let chars = text.chars().count();
    let rounds = (2_000_000 / chars.max(1)).clamp(1, 200);
    let started = Instant::now();
    let mut total = 0usize;
    for _ in 0..rounds {
        total += restorer.restore(&text, args.letters).len();
    }
    let seconds = started.elapsed().as_secs_f64();
    let per_page = seconds / rounds as f64 / (chars as f64 / 3_000.0);
    println!(
        "model              {} contexts, {:.2} MB",
        restorer.model().len(),
        restorer.model().byte_len() as f64 / 1e6
    );
    println!("input              {chars} chars x {rounds} rounds");
    println!("throughput         {:.1} M chars/s", (chars * rounds) as f64 / seconds / 1e6);
    println!("per 3,000-char page {:.3} ms", per_page * 1000.0);
    std::hint::black_box(total);
    Ok(())
}

fn run_restore(args: &Args) -> Result<(), String> {
    let restorer = load_model(args)?;
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        writeln!(stdout, "{}", restorer.restore(&line, args.letters)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let result = parse().and_then(|args| match args.command.as_str() {
        "train" => run_train(&args),
        "eval" => run_eval(&args),
        "bench" => run_bench(&args),
        "restore" => run_restore(&args),
        _ => Err(usage()),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
