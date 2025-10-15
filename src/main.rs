use anyhow::Result;
use clap::Parser;
use colored::*;
use std::path::PathBuf;

mod search;
mod matcher;
mod output;
mod walker;

use crate::search::SearchEngine;

/// High-performance file search tool with parallel traversal
#[derive(Parser, Debug)]
#[command(
    name = "fs",
    author,
    version,
    about = "Lightning-fast file search with regex support",
    long_about = "A high-performance file search tool that rivals ripgrep.\n\
                  Features parallel directory traversal, regex matching, and smart filtering."
)]
struct Args {
    /// Search pattern (regex supported)
    #[arg(value_name = "PATTERN")]
    pattern: String,

    /// Paths to search (default: current directory)
    #[arg(value_name = "PATH", default_value = ".")]
    paths: Vec<PathBuf>,

    /// Case-insensitive search
    #[arg(short = 'i', long)]
    ignore_case: bool,

    /// Search file names only (not content)
    #[arg(short = 'f', long = "files")]
    filename_only: bool,

    /// Show line numbers
    #[arg(short = 'n', long = "line-number")]
    line_numbers: bool,

    /// Show only matching file paths
    #[arg(short = 'l', long = "files-with-matches")]
    files_with_matches: bool,

    /// Count matches per file
    #[arg(short = 'c', long)]
    count: bool,

    /// Invert match (show non-matching lines)
    #[arg(short = 'v', long = "invert-match")]
    invert: bool,

    /// Follow symbolic links
    #[arg(short = 'L', long = "follow")]
    follow_links: bool,

    /// Search hidden files
    #[arg(long = "hidden")]
    hidden: bool,

    /// Disable .gitignore filtering
    #[arg(long = "no-ignore")]
    no_ignore: bool,

    /// Max depth to search
    #[arg(short = 'd', long = "max-depth", value_name = "NUM")]
    max_depth: Option<usize>,

    /// File type filter (e.g., "rs", "py", "js")
    #[arg(short = 't', long = "type", value_name = "TYPE")]
    file_type: Vec<String>,

    /// Glob pattern to include
    #[arg(short = 'g', long = "glob", value_name = "GLOB")]
    glob: Vec<String>,

    /// Glob pattern to exclude
    #[arg(long = "exclude", value_name = "GLOB")]
    exclude: Vec<String>,

    /// Number of threads (default: CPU count)
    #[arg(short = 'j', long = "threads", value_name = "NUM")]
    threads: Option<usize>,

    /// Disable colored output
    #[arg(long = "no-color")]
    no_color: bool,

    /// Show context lines before match
    #[arg(short = 'B', long = "before-context", value_name = "NUM")]
    before_context: Option<usize>,

    /// Show context lines after match
    #[arg(short = 'A', long = "after-context", value_name = "NUM")]
    after_context: Option<usize>,

    /// Show context lines around match
    #[arg(short = 'C', long = "context", value_name = "NUM")]
    context: Option<usize>,

    /// Use mmap for file reading (faster for large files)
    #[arg(long = "mmap")]
    use_mmap: bool,

    /// Show file size and modified time
    #[arg(long = "stats")]
    show_stats: bool,

    /// Sort results by file path
    #[arg(long = "sort")]
    sort: bool,
}

impl Args {
    fn before_context_lines(&self) -> usize {
        self.context.or(self.before_context).unwrap_or(0)
    }

    fn after_context_lines(&self) -> usize {
        self.context.or(self.after_context).unwrap_or(0)
    }
}

fn main() -> Result<()> {
    let args = Args::parse();

    // Disable colors if requested or not a TTY
    if args.no_color || !atty::is(atty::Stream::Stdout) {
        colored::control::set_override(false);
    }

    // Set thread count
    if let Some(threads) = args.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()?;
    }

    // Create search engine
    let mut engine = SearchEngine::new(&args.pattern, args.ignore_case)?;

    engine.set_filename_only(args.filename_only);
    engine.set_line_numbers(args.line_numbers);
    engine.set_files_with_matches(args.files_with_matches);
    engine.set_count_only(args.count);
    engine.set_invert(args.invert);
    engine.set_follow_links(args.follow_links);
    engine.set_hidden(args.hidden);
    engine.set_no_ignore(args.no_ignore);
    engine.set_max_depth(args.max_depth);
    engine.set_file_types(args.file_type);
    engine.set_globs(args.glob);
    engine.set_excludes(args.exclude);
    engine.set_use_mmap(args.use_mmap);
    engine.set_show_stats(args.show_stats);
    engine.set_sort(args.sort);
    engine.set_context(args.before_context_lines(), args.after_context_lines());

    // Execute search
    let start = std::time::Instant::now();
    let stats = engine.search(&args.paths)?;
    let elapsed = start.elapsed();

    // Print summary if verbose or no matches
    if stats.files_searched > 0 && (stats.matches == 0 || args.count) {
        eprintln!(
            "\n{} Searched {} files in {:.2}s ({} matches in {} files)",
            "Summary:".bright_cyan().bold(),
            stats.files_searched,
            elapsed.as_secs_f64(),
            stats.matches,
            stats.files_with_matches
        );
    }

    Ok(())
}
