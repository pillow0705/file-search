use anyhow::Result;
use memmap2::Mmap;
use rayon::prelude::*;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::matcher::Matcher;
use crate::output::{OutputFormatter, SearchStats};
use crate::walker::Walker;

pub struct SearchEngine {
    matcher: Matcher,
    filename_only: bool,
    line_numbers: bool,
    files_with_matches: bool,
    count_only: bool,
    use_mmap: bool,
    show_stats: bool,
    sort: bool,
    context_before: usize,
    context_after: usize,
    walker: Walker,
}

impl SearchEngine {
    pub fn new(pattern: &str, ignore_case: bool) -> Result<Self> {
        let matcher = Matcher::new(pattern, ignore_case, false)?;
        let walker = Walker::new();

        Ok(Self {
            matcher,
            filename_only: false,
            line_numbers: false,
            files_with_matches: false,
            count_only: false,
            use_mmap: false,
            show_stats: false,
            sort: false,
            context_before: 0,
            context_after: 0,
            walker,
        })
    }

    pub fn set_filename_only(&mut self, value: bool) {
        self.filename_only = value;
    }

    pub fn set_line_numbers(&mut self, value: bool) {
        self.line_numbers = value;
    }

    pub fn set_files_with_matches(&mut self, value: bool) {
        self.files_with_matches = value;
    }

    pub fn set_count_only(&mut self, value: bool) {
        self.count_only = value;
    }

    pub fn set_invert(&mut self, value: bool) {
        if value {
            // Recreate matcher with invert flag
            let pattern = self.matcher.pattern();
            self.matcher = Matcher::new(pattern, false, true).unwrap();
        }
    }

    pub fn set_follow_links(&mut self, value: bool) {
        self.walker = std::mem::replace(&mut self.walker, Walker::new())
            .follow_links(value);
    }

    pub fn set_hidden(&mut self, value: bool) {
        self.walker = std::mem::replace(&mut self.walker, Walker::new())
            .hidden(value);
    }

    pub fn set_no_ignore(&mut self, value: bool) {
        self.walker = std::mem::replace(&mut self.walker, Walker::new())
            .no_ignore(value);
    }

    pub fn set_max_depth(&mut self, depth: Option<usize>) {
        self.walker = std::mem::replace(&mut self.walker, Walker::new())
            .max_depth(depth);
    }

    pub fn set_file_types(&mut self, types: Vec<String>) {
        self.walker = std::mem::replace(&mut self.walker, Walker::new())
            .file_types(types);
    }

    pub fn set_globs(&mut self, globs: Vec<String>) {
        if let Ok(walker) = std::mem::replace(&mut self.walker, Walker::new())
            .include_globs(globs)
        {
            self.walker = walker;
        }
    }

    pub fn set_excludes(&mut self, excludes: Vec<String>) {
        if let Ok(walker) = std::mem::replace(&mut self.walker, Walker::new())
            .exclude_globs(excludes)
        {
            self.walker = walker;
        }
    }

    pub fn set_use_mmap(&mut self, value: bool) {
        self.use_mmap = value;
    }

    pub fn set_show_stats(&mut self, value: bool) {
        self.show_stats = value;
    }

    pub fn set_sort(&mut self, value: bool) {
        self.sort = value;
    }

    pub fn set_context(&mut self, before: usize, after: usize) {
        self.context_before = before;
        self.context_after = after;
    }

    pub fn search(&self, paths: &[PathBuf]) -> Result<SearchStats> {
        let mut files = self.walker.walk(paths);

        if self.sort {
            files.sort();
        }

        let stats = Arc::new(Mutex::new(SearchStats::new()));
        let formatter = OutputFormatter::new(self.line_numbers, self.show_stats);

        if self.filename_only {
            self.search_filenames(&files, &stats, &formatter);
        } else {
            self.search_contents(&files, &stats, &formatter);
        }

        let final_stats = Arc::try_unwrap(stats)
            .unwrap_or_else(|arc| (*arc.lock().unwrap()).clone())
            .into_inner()
            .unwrap();

        Ok(final_stats)
    }

    fn search_filenames(
        &self,
        files: &[PathBuf],
        stats: &Arc<Mutex<SearchStats>>,
        formatter: &OutputFormatter,
    ) {
        let pattern = self.matcher.pattern();

        files.par_iter().for_each(|path| {
            stats.lock().unwrap().increment_files();

            if self.walker.matches_filename(path, pattern) {
                formatter.print_filename_match(path);
                stats.lock().unwrap().add_matches(1);
            }
        });
    }

    fn search_contents(
        &self,
        files: &[PathBuf],
        stats: &Arc<Mutex<SearchStats>>,
        formatter: &OutputFormatter,
    ) {
        let results: Vec<_> = files
            .par_iter()
            .filter_map(|path| {
                stats.lock().unwrap().increment_files();

                let matches = if self.use_mmap {
                    self.search_file_mmap(path)
                } else {
                    self.search_file_buffered(path)
                };

                matches.ok().filter(|m| !m.is_empty()).map(|m| (path.clone(), m))
            })
            .collect();

        // Print results
        for (path, matches) in results {
            stats.lock().unwrap().add_matches(matches.len());

            if self.count_only {
                formatter.print_file_with_count(&path, matches.len());
            } else if self.files_with_matches {
                formatter.print_filename_match(&path);
            } else {
                formatter.print_file_header(&path);

                if self.show_stats {
                    if let Ok(metadata) = std::fs::metadata(&path) {
                        if let Ok(modified) = metadata.modified() {
                            formatter.print_stats(&path, metadata.len(), modified);
                        }
                    }
                }

                let lines = self.read_file_lines(&path).unwrap_or_default();

                for m in &matches {
                    let context_before = self.get_context_before(&lines, m.line_number);
                    let context_after = self.get_context_after(&lines, m.line_number);
                    formatter.print_match(m, &context_before, &context_after);
                }

                println!();
            }
        }
    }

    fn search_file_buffered(&self, path: &Path) -> Result<Vec<crate::matcher::Match>> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        let mut matches = Vec::new();

        for (line_num, line) in reader.lines().enumerate() {
            if let Ok(content) = line {
                if self.matcher.is_match(&content) {
                    matches.push(crate::matcher::Match {
                        line_number: line_num + 1,
                        content,
                        byte_offset: 0,
                    });
                }
            }
        }

        Ok(matches)
    }

    fn search_file_mmap(&self, path: &Path) -> Result<Vec<crate::matcher::Match>> {
        let file = File::open(path)?;
        let mmap = unsafe { Mmap::map(&file)? };
        let content = std::str::from_utf8(&mmap)?;

        Ok(self.matcher.find_matches(content))
    }

    fn read_file_lines(&self, path: &Path) -> Result<Vec<String>> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        reader.lines().collect()
    }

    fn get_context_before(&self, lines: &[String], line_num: usize) -> Vec<String> {
        if self.context_before == 0 || line_num <= 1 {
            return Vec::new();
        }

        let start = line_num.saturating_sub(self.context_before + 1);
        let end = line_num.saturating_sub(1);

        lines.get(start..end).map(|s| s.to_vec()).unwrap_or_default()
    }

    fn get_context_after(&self, lines: &[String], line_num: usize) -> Vec<String> {
        if self.context_after == 0 {
            return Vec::new();
        }

        let start = line_num;
        let end = (start + self.context_after).min(lines.len());

        lines.get(start..end).map(|s| s.to_vec()).unwrap_or_default()
    }
}

impl Clone for SearchStats {
    fn clone(&self) -> Self {
        Self {
            files_searched: self.files_searched,
            files_with_matches: self.files_with_matches,
            matches: self.matches,
        }
    }
}
