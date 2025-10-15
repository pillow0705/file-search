use regex::{Regex, RegexBuilder};
use anyhow::Result;

pub struct Matcher {
    regex: Regex,
    pattern: String,
    invert: bool,
}

impl Matcher {
    pub fn new(pattern: &str, ignore_case: bool, invert: bool) -> Result<Self> {
        let regex = RegexBuilder::new(pattern)
            .case_insensitive(ignore_case)
            .multi_line(true)
            .build()?;

        Ok(Self {
            regex,
            pattern: pattern.to_string(),
            invert,
        })
    }

    pub fn is_match(&self, text: &str) -> bool {
        let matched = self.regex.is_match(text);
        if self.invert {
            !matched
        } else {
            matched
        }
    }

    pub fn find_matches(&self, text: &str) -> Vec<Match> {
        if self.invert {
            // For inverted match, return lines that don't match
            text.lines()
                .enumerate()
                .filter(|(_, line)| !self.regex.is_match(line))
                .map(|(line_num, content)| Match {
                    line_number: line_num + 1,
                    content: content.to_string(),
                    byte_offset: 0,
                })
                .collect()
        } else {
            text.lines()
                .enumerate()
                .filter(|(_, line)| self.regex.is_match(line))
                .map(|(line_num, content)| Match {
                    line_number: line_num + 1,
                    content: content.to_string(),
                    byte_offset: 0,
                })
                .collect()
        }
    }

    pub fn find_all_in_line(&self, line: &str) -> Vec<(usize, usize)> {
        self.regex
            .find_iter(line)
            .map(|m| (m.start(), m.end()))
            .collect()
    }

    pub fn pattern(&self) -> &str {
        &self.pattern
    }
}

#[derive(Debug, Clone)]
pub struct Match {
    pub line_number: usize,
    pub content: String,
    pub byte_offset: usize,
}
