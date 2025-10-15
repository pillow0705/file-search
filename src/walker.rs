use ignore::WalkBuilder;
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::path::{Path, PathBuf};
use anyhow::Result;

pub struct Walker {
    follow_links: bool,
    hidden: bool,
    no_ignore: bool,
    max_depth: Option<usize>,
    file_types: Vec<String>,
    include_globs: Option<GlobSet>,
    exclude_globs: Option<GlobSet>,
}

impl Walker {
    pub fn new() -> Self {
        Self {
            follow_links: false,
            hidden: false,
            no_ignore: false,
            max_depth: None,
            file_types: Vec::new(),
            include_globs: None,
            exclude_globs: None,
        }
    }

    pub fn follow_links(mut self, follow: bool) -> Self {
        self.follow_links = follow;
        self
    }

    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    pub fn no_ignore(mut self, no_ignore: bool) -> Self {
        self.no_ignore = no_ignore;
        self
    }

    pub fn max_depth(mut self, depth: Option<usize>) -> Self {
        self.max_depth = depth;
        self
    }

    pub fn file_types(mut self, types: Vec<String>) -> Self {
        self.file_types = types;
        self
    }

    pub fn include_globs(mut self, globs: Vec<String>) -> Result<Self> {
        if !globs.is_empty() {
            let mut builder = GlobSetBuilder::new();
            for glob in globs {
                builder.add(Glob::new(&glob)?);
            }
            self.include_globs = Some(builder.build()?);
        }
        Ok(self)
    }

    pub fn exclude_globs(mut self, globs: Vec<String>) -> Result<Self> {
        if !globs.is_empty() {
            let mut builder = GlobSetBuilder::new();
            for glob in globs {
                builder.add(Glob::new(&glob)?);
            }
            self.exclude_globs = Some(builder.build()?);
        }
        Ok(self)
    }

    pub fn walk(&self, paths: &[PathBuf]) -> Vec<PathBuf> {
        let mut builder = WalkBuilder::new(&paths[0]);

        for path in &paths[1..] {
            builder.add(path);
        }

        builder
            .follow_links(self.follow_links)
            .hidden(self.hidden)
            .git_ignore(!self.no_ignore)
            .git_global(!self.no_ignore)
            .git_exclude(!self.no_ignore)
            .threads(num_cpus::get())
            .max_depth(self.max_depth);

        let walker = builder.build_parallel();

        let (tx, rx) = crossbeam::channel::unbounded();

        walker.run(|| {
            let tx = tx.clone();
            let file_types = self.file_types.clone();
            let include_globs = self.include_globs.clone();
            let exclude_globs = self.exclude_globs.clone();

            Box::new(move |result| {
                if let Ok(entry) = result {
                    if entry.file_type().map_or(false, |ft| ft.is_file()) {
                        let path = entry.path();

                        // Check file type filter
                        if !file_types.is_empty() {
                            if let Some(ext) = path.extension() {
                                if let Some(ext_str) = ext.to_str() {
                                    if !file_types.iter().any(|t| t == ext_str) {
                                        return ignore::WalkState::Continue;
                                    }
                                }
                            } else {
                                return ignore::WalkState::Continue;
                            }
                        }

                        // Check exclude globs
                        if let Some(ref excludes) = exclude_globs {
                            if excludes.is_match(path) {
                                return ignore::WalkState::Continue;
                            }
                        }

                        // Check include globs
                        if let Some(ref includes) = include_globs {
                            if !includes.is_match(path) {
                                return ignore::WalkState::Continue;
                            }
                        }

                        let _ = tx.send(path.to_path_buf());
                    }
                }
                ignore::WalkState::Continue
            })
        });

        drop(tx);
        rx.iter().collect()
    }

    pub fn matches_filename(&self, path: &Path, pattern: &str) -> bool {
        if let Some(filename) = path.file_name() {
            if let Some(name) = filename.to_str() {
                return name.contains(pattern);
            }
        }
        false
    }
}
