//! Auto-filled Project description from the README (docs/spec.md §4.3).
//!
//! Takes the first meaningful line, strips markdown, and skips generic headings
//! ("Overview", "Introduction", …) and the Project's own name.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const README_NAMES: [&str; 5] = [
    "readme.md",
    "readme.markdown",
    "readme.txt",
    "readme.rst",
    "readme",
];
const MAX_README_BYTES: u64 = 16 * 1024;
const MAX_DESCRIPTION_CHARS: usize = 200;
const GENERIC_HEADINGS: [&str; 7] = [
    "overview",
    "introduction",
    "about",
    "readme",
    "description",
    "contents",
    "table of contents",
];

/// The description for the Project at `dir` named `project_name`, or `""` if nothing fits.
pub fn description_for(dir: &Path, project_name: &str) -> String {
    find_readme(dir)
        .and_then(|path| read_head(&path))
        .map(|text| first_meaningful_line(&text, project_name))
        .unwrap_or_default()
}

fn find_readme(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .collect();
    README_NAMES.iter().find_map(|wanted| {
        files
            .iter()
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().to_lowercase() == *wanted)
            })
            .cloned()
    })
}

fn read_head(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_README_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// First line that still says something after markdown is stripped.
pub fn first_meaningful_line(text: &str, project_name: &str) -> String {
    let own_name = normalize_words(project_name);
    let mut in_code_fence = false;
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.starts_with("```") || line.starts_with("~~~") {
            in_code_fence = !in_code_fence;
            continue;
        }
        if in_code_fence || is_markup_only(line) {
            continue;
        }
        let cleaned = strip_markdown(line);
        let words = normalize_words(&cleaned);
        if words.is_empty() || GENERIC_HEADINGS.contains(&words.as_str()) || words == own_name {
            continue;
        }
        return truncate(&cleaned, MAX_DESCRIPTION_CHARS);
    }
    String::new()
}

/// Lines that carry no prose: blank, rules, setext underlines, badges, images, HTML, tables.
fn is_markup_only(line: &str) -> bool {
    line.is_empty()
        || line
            .chars()
            .all(|c| matches!(c, '=' | '-' | '*' | '_' | ' '))
        || line.starts_with("[![")
        || line.starts_with("![")
        || line.starts_with('<')
        || line.starts_with('|')
}

fn strip_markdown(line: &str) -> String {
    let line = line.trim_start_matches('#').trim_start_matches('>').trim();
    let line = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.strip_prefix("+ "))
        .unwrap_or(line);
    let without_links = replace_links(line);
    without_links
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '`'))
        .collect::<String>()
        .trim()
        .trim_end_matches(':')
        .trim()
        .to_string()
}

/// `[text](url)` → `text`.
fn replace_links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find("](") else {
            break;
        };
        let after_text = &after_open[close + 2..];
        let Some(end) = after_text.find(')') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(&after_open[..close]);
        rest = &after_text[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Lowercase words separated by single spaces; `_` and `-` count as spaces.
fn normalize_words(s: &str) -> String {
    s.to_lowercase()
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let cut: String = s.chars().take(max_chars - 1).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_a_heading_as_the_description() {
        let text = "# Brain MRI Tumor Detection\n\nA CNN that...";

        assert_eq!(
            first_meaningful_line(text, "brainscans"),
            "Brain MRI Tumor Detection"
        );
    }

    #[test]
    fn skips_generic_headings() {
        let text = "# Overview\n\nPredicts house prices with **gradient boosting**.";

        assert_eq!(
            first_meaningful_line(text, "python_project"),
            "Predicts house prices with gradient boosting."
        );
    }

    #[test]
    fn skips_the_projects_own_name() {
        let text = "# Premier League Predictor\nForecasts match results from past seasons.";

        assert_eq!(
            first_meaningful_line(text, "premier_league_predictor"),
            "Forecasts match results from past seasons."
        );
    }

    #[test]
    fn skips_badges_html_rules_and_code() {
        let text = "[![build](https://x/badge.svg)](https://x)\n<p align=\"center\">\n---\n```\ncargo run\n```\nThe real line.";

        assert_eq!(first_meaningful_line(text, "x"), "The real line.");
    }

    #[test]
    fn keeps_link_text_and_drops_urls() {
        let text = "Built on [Tauri](https://tauri.app) and React.";

        assert_eq!(
            first_meaningful_line(text, "x"),
            "Built on Tauri and React."
        );
    }

    #[test]
    fn returns_empty_when_nothing_fits() {
        assert_eq!(
            first_meaningful_line("# Introduction\n\n# Overview\n", "x"),
            ""
        );
    }

    #[test]
    fn truncates_very_long_lines() {
        let long = "word ".repeat(100);

        let desc = first_meaningful_line(&long, "x");

        assert_eq!(desc.chars().count(), MAX_DESCRIPTION_CHARS);
        assert!(desc.ends_with('…'));
    }

    #[test]
    fn finds_readme_case_insensitively_and_reads_it() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("ReadMe.MD"), "# scrollskill\n").unwrap();

        assert_eq!(description_for(tmp.path(), "doomscroll"), "scrollskill");
    }

    #[test]
    fn no_readme_means_empty_description() {
        let tmp = tempfile::tempdir().unwrap();

        assert_eq!(description_for(tmp.path(), "x"), "");
    }

    #[test]
    fn tolerates_non_utf8_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("README.txt"), b"Caf\xe9 project notes").unwrap();

        assert!(description_for(tmp.path(), "x").starts_with("Caf"));
    }
}
