//! `docdrop` command-line tool.

mod watch;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use docdrop_core::{convert_file, BackendChoice, ConvertOptions};

/// Convert documents (DOCX, PPTX, XLSX, PDF, …) to Markdown.
#[derive(Parser, Debug)]
#[command(
    name = "docdrop",
    version,
    about,
    args_conflicts_with_subcommands = true,
    subcommand_negates_reqs = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Files or folders to convert (folders are searched recursively).
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// Write .md files into this folder instead of next to each original.
    #[arg(short, long, value_name = "DIR")]
    output: Option<PathBuf>,
    /// Which converter to use.
    #[arg(long, value_enum, default_value_t = Backend::Auto)]
    backend: Backend,
    /// Print Markdown to standard output instead of writing files.
    #[arg(long, conflicts_with = "output")]
    stdout: bool,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Watch a folder and convert new or changed files automatically.
    Watch {
        /// Folder to watch (recursively).
        dir: PathBuf,
        /// Write .md files into this folder instead of next to each original.
        #[arg(short, long, value_name = "DIR")]
        output: Option<PathBuf>,
        /// Which converter to use.
        #[arg(long, value_enum, default_value_t = Backend::Auto)]
        backend: Backend,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Backend {
    Auto,
    Native,
    Python,
}

impl From<Backend> for BackendChoice {
    fn from(b: Backend) -> Self {
        match b {
            Backend::Auto => BackendChoice::Auto,
            Backend::Native => BackendChoice::Native,
            Backend::Python => BackendChoice::Python,
        }
    }
}

/// Extensions picked up when walking a folder (explicit files are always tried).
/// `.md` is excluded so our own outputs are never re-converted.
const FOLDER_EXTS: &[&str] = &[
    "docx", "pptx", "xlsx", "xls", "csv", "json", "html", "htm", "txt", "pdf",
];

/// One file to convert and where its Markdown goes (relative to `-o`).
struct Job {
    src: PathBuf,
    rel_out: PathBuf,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::Watch {
            dir,
            output,
            backend,
        }) => watch::run(&dir, output.as_deref(), options(backend)).map(|()| true),
        None => run(cli),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// Returns Ok(false) if any file failed.
fn run(cli: Cli) -> Result<bool> {
    let jobs = collect(&cli.inputs)?;
    if jobs.is_empty() {
        bail!("no supported files found");
    }
    let opts = ConvertOptions {
        backend: cli.backend.into(),
        ..Default::default()
    };
    let (mut ok, mut failed) = (0usize, 0usize);
    for job in &jobs {
        match convert_one(job, &cli, &opts) {
            Ok(msg) => {
                ok += 1;
                eprintln!("ok    {msg}");
            }
            Err(e) => {
                failed += 1;
                eprintln!("FAIL  {}: {e:#}", job.src.display());
            }
        }
    }
    eprintln!("\nConverted {ok}, failed {failed}.");
    Ok(failed == 0)
}

fn convert_one(job: &Job, cli: &Cli, opts: &ConvertOptions) -> Result<String> {
    let r = convert_file(&job.src, opts)?;
    let tag = format!("{} via {}", r.format, r.backend_used);
    if cli.stdout {
        print!("{}", r.markdown);
        if !r.markdown.ends_with('\n') {
            println!();
        }
        return Ok(format!("{} ({tag})", job.src.display()));
    }
    let dest = write_markdown(job, cli.output.as_deref(), &r.markdown)?;
    for w in &r.warnings {
        eprintln!("      warning: {w}");
    }
    Ok(format!(
        "{} -> {} ({tag})",
        job.src.display(),
        dest.display()
    ))
}

fn options(backend: Backend) -> ConvertOptions {
    ConvertOptions {
        backend: backend.into(),
        ..Default::default()
    }
}

/// Write Markdown next to the source, or under `output` at `job.rel_out`.
fn write_markdown(job: &Job, output: Option<&Path>, markdown: &str) -> Result<PathBuf> {
    let dest = match output {
        Some(dir) => dir.join(&job.rel_out),
        None => job.src.with_extension("md"),
    };
    if dest == job.src {
        bail!("refusing to overwrite the input file");
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("could not create {}", parent.display()))?;
    }
    std::fs::write(&dest, markdown)
        .with_context(|| format!("could not write {}", dest.display()))?;
    Ok(dest)
}

fn collect(inputs: &[PathBuf]) -> Result<Vec<Job>> {
    let mut jobs = Vec::new();
    for input in inputs {
        if input.is_dir() {
            for entry in walkdir::WalkDir::new(input).sort_by_file_name() {
                let entry = entry.with_context(|| format!("could not read {}", input.display()))?;
                let p = entry.path();
                if entry.file_type().is_file() && has_folder_ext(p) {
                    let rel = p.strip_prefix(input).unwrap_or(p).with_extension("md");
                    jobs.push(Job {
                        src: p.to_path_buf(),
                        rel_out: rel,
                    });
                }
            }
        } else if input.is_file() {
            let name = input.file_name().map(PathBuf::from).unwrap_or_default();
            jobs.push(Job {
                src: input.clone(),
                rel_out: name.with_extension("md"),
            });
        } else {
            bail!("{} does not exist", input.display());
        }
    }
    Ok(jobs)
}

fn has_folder_ext(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| FOLDER_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}
