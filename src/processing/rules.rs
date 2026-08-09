use std::collections::HashSet;
use std::path::Path;

use aho_corasick::{AhoCorasick, MatchKind};

use crate::error::{Result, msg};
use crate::i18n::locale;
use crate::logging::Logger;
use crate::util::format_message;

#[derive(Debug, Clone)]
pub struct ReplaceRule {
    pub from: String,
    pub to: String,
}

#[derive(Debug)]
pub struct ReplacementEngine {
    rules: Vec<ReplaceRule>,
    matcher: AhoCorasick,
}

impl ReplacementEngine {
    pub fn new(rules: &[ReplaceRule]) -> Result<Self> {
        validate_rules(rules)?;

        let patterns = rules.iter().map(|rule| rule.from.as_str());
        let matcher = AhoCorasick::builder()
            .match_kind(MatchKind::LeftmostFirst)
            .build(patterns)
            .map_err(|error| msg(format!("Unable to build replacement matcher: {error}")))?;

        Ok(Self {
            rules: rules.to_vec(),
            matcher,
        })
    }

    pub fn apply(&self, original: &str) -> (String, usize) {
        let (updated, count, _) = self.apply_with_details(original);
        (updated, count)
    }

    pub(crate) fn apply_with_details(
        &self,
        original: &str,
    ) -> (String, usize, Vec<(String, String, usize)>) {
        let mut updated = String::with_capacity(original.len());
        let mut cursor = 0usize;
        let mut total_replacements = 0usize;
        let mut counts = vec![0usize; self.rules.len()];

        for matched in self.matcher.find_iter(original) {
            updated.push_str(&original[cursor..matched.start()]);
            let pattern_id = matched.pattern().as_usize();
            updated.push_str(&self.rules[pattern_id].to);
            counts[pattern_id] += 1;
            total_replacements += 1;
            cursor = matched.end();
        }

        if total_replacements == 0 {
            return (original.to_string(), 0, Vec::new());
        }

        updated.push_str(&original[cursor..]);
        let details = self
            .rules
            .iter()
            .zip(counts)
            .filter(|(_, count)| *count > 0)
            .map(|(rule, count)| (rule.from.clone(), rule.to.clone(), count))
            .collect();

        (updated, total_replacements, details)
    }
}

pub(crate) fn load_rules(
    path: &Path,
    debug: bool,
    logger: &mut Logger,
) -> Result<Vec<ReplaceRule>> {
    let content = crate::encoding::read_utf8_text(path)?;
    let mut rules = Vec::new();

    for (index, raw_line) in content.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.strip_prefix('\u{feff}').unwrap_or(raw_line);

        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }

        let Some((from, to)) = line.split_once('=') else {
            return Err(msg(format_message(
                &locale().errors.replace_line_missing_equal,
                &[line_number.to_string()],
            )));
        };

        if from.is_empty() {
            return Err(msg(format_message(
                &locale().errors.replace_line_empty_from,
                &[line_number.to_string()],
            )));
        }

        let rule = ReplaceRule {
            from: from.to_string(),
            to: if to == "[rm]" {
                String::new()
            } else {
                to.to_string()
            },
        };

        if debug {
            logger.log(format_message(
                &locale().runtime.loaded_rule,
                &[
                    line_number.to_string(),
                    format!("{:?}", rule.from),
                    format!("{:?}", rule.to),
                ],
            ));
        }

        rules.push(rule);
    }

    validate_rules(&rules)?;
    Ok(rules)
}

fn validate_rules(rules: &[ReplaceRule]) -> Result<()> {
    let mut sources = HashSet::with_capacity(rules.len());
    for rule in rules {
        if rule.from.is_empty() {
            return Err(msg("Replacement source text cannot be empty"));
        }
        if !sources.insert(&rule.from) {
            return Err(msg(format!(
                "Duplicate replacement source is not allowed: {:?}",
                rule.from
            )));
        }
    }
    Ok(())
}

pub fn benchmark_load_rules(path: &Path) -> Vec<ReplaceRule> {
    let mut logger = Logger::silent();
    load_rules(path, false, &mut logger).expect("benchmark fixture should contain valid rules")
}

pub fn try_apply_replacements(original: &str, rules: &[ReplaceRule]) -> Result<(String, usize)> {
    let engine = ReplacementEngine::new(rules)?;
    let (updated, count, _) = engine.apply_with_details(original);
    Ok((updated, count))
}

pub fn apply_replacements(original: &str, rules: &[ReplaceRule]) -> Result<(String, usize)> {
    try_apply_replacements(original, rules)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(from: &str, to: &str) -> ReplaceRule {
        ReplaceRule {
            from: from.to_string(),
            to: to.to_string(),
        }
    }

    #[test]
    fn uses_leftmost_first_rule_order() {
        let engine = ReplacementEngine::new(&[rule("a", "A"), rule("ab", "AB")]).unwrap();
        let (updated, count, _) = engine.apply_with_details("ab a");
        assert_eq!(updated, "Ab A");
        assert_eq!(count, 2);
    }

    #[test]
    fn replacement_results_do_not_chain() {
        let engine = ReplacementEngine::new(&[rule("a", "b"), rule("b", "c")]).unwrap();
        let (updated, count, _) = engine.apply_with_details("a b");
        assert_eq!(updated, "b c");
        assert_eq!(count, 2);
    }

    #[test]
    fn duplicate_sources_are_rejected() {
        let error = ReplacementEngine::new(&[rule("same", "a"), rule("same", "b")]).unwrap_err();
        assert!(error.to_string().contains("Duplicate replacement source"));
    }
}
