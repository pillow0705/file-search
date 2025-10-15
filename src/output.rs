use colored::*;
use std::path::Path;
use crate::matcher::Match;

pub struct OutputFormatter {
    line_numbers: bool,
    show_stats: bool,
}

impl OutputFormatter {
    pub fn new(line_numbers: bool, show_stats: bool) -> Self {
        Self {
            line_numbers,
            show_stats,
        }
    }

    pub fn print_file_header(&self, path: &Path) {
        println!("{}", path.display().to_string().bright_magenta().bold());
    }

    pub fn print_match(&self, m: &Match, context_before: &[String], context_after: &[String]) {
        // Print context before
        for (i, line) in context_before.iter().enumerate() {
            let line_num = m.line_number.saturating_sub(context_before.len()) + i;
            if self.line_numbers {
                print!("{}{}  ", line_num.to_string().bright_blue(), ":".bright_black());
            }
            println!("{}", line.bright_black());
        }

        // Print the match
        if self.line_numbers {
            print!("{}{}  ", m.line_number.to_string().bright_green().bold(), ":".bright_black());
        }

        // Highlight matched content
        println!("{}", self.highlight_match(&m.content));

        // Print context after
        for (i, line) in context_after.iter().enumerate() {
            let line_num = m.line_number + i + 1;
            if self.line_numbers {
                print!("{}{}  ", line_num.to_string().bright_blue(), ":".bright_black());
            }
            println!("{}", line.bright_black());
        }

        // Add separator if there's context
        if !context_before.is_empty() || !context_after.is_empty() {
            println!("{}", "--".bright_black());
        }
    }

    fn highlight_match(&self, line: &str) -> ColoredString {
        // Simple highlighting - in a real implementation, you'd want to
        // use the regex to find exact matches and highlight only those
        line.bright_white().bold()
    }

    pub fn print_file_with_count(&self, path: &Path, count: usize) {
        println!(
            "{}{}{}",
            path.display().to_string().bright_magenta(),
            ":".bright_black(),
            count.to_string().bright_green().bold()
        );
    }

    pub fn print_filename_match(&self, path: &Path) {
        println!("{}", path.display().to_string().bright_magenta());
    }

    pub fn print_stats(&self, path: &Path, size: u64, modified: std::time::SystemTime) {
        if self.show_stats {
            use humansize::{format_size, BINARY};
            use chrono::{DateTime, Local};

            let size_str = format_size(size, BINARY);
            let modified_dt: DateTime<Local> = modified.into();
            let modified_str = modified_dt.format("%Y-%m-%d %H:%M:%S");

            println!(
                "  {} Size: {}, Modified: {}",
                "│".bright_black(),
                size_str.bright_cyan(),
                modified_str.bright_yellow()
            );
        }
    }
}

pub struct SearchStats {
    pub files_searched: usize,
    pub files_with_matches: usize,
    pub matches: usize,
}

impl SearchStats {
    pub fn new() -> Self {
        Self {
            files_searched: 0,
            files_with_matches: 0,
            matches: 0,
        }
    }

    pub fn increment_files(&mut self) {
        self.files_searched += 1;
    }

    pub fn add_matches(&mut self, count: usize) {
        if count > 0 {
            self.files_with_matches += 1;
            self.matches += count;
        }
    }
}
