use std::path::Path;

use crate::error::{msg, Result};
use crate::i18n::locale;
use crate::logging::Logger;
use crate::util::format_message;

#[derive(Debug, Clone)]
pub struct ReplaceRule {
    pub from: String,
    pub to: String,
}

pub(crate) fn load_rules(path: &Path, debug: bool, logger: &mut Logger) -> Result<Vec<ReplaceRule>> {
    let content = crate::encoding::read_utf8_text(path)?;

    let mut rules = Vec::new();

    for (index, raw_line) in content.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.strip_prefix('\u{feff}').unwrap_or(raw_line);

        if line.trim().is_empty() {
            continue;
        }
        if line.trim_start().starts_with('#') {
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

        let to = if to == "[rm]" {
            String::new()
        } else {
            to.to_string()
        };

        let rule = ReplaceRule {
            from: from.to_string(),
            to,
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

    Ok(rules)
}

pub fn benchmark_load_rules(path: &Path) -> Vec<ReplaceRule> {
    let mut logger = Logger::silent();
    load_rules(path, false, &mut logger).expect("benchmark fixture should contain valid rules")
}

pub(crate) fn apply_replacements_with_details(
    original: &str,
    rules: &[ReplaceRule],
) -> (String, usize, Vec<(String, String, usize)>) {
    let mut updated = original.to_string();
    let mut total_replacements = 0usize;
    let mut per_rule_replacements = Vec::new();

    for rule in rules {
        let count = updated.matches(&rule.from).count();
        if count == 0 {
            continue;
        }

        updated = updated.replace(&rule.from, &rule.to);
        total_replacements += count;
        per_rule_replacements.push((rule.from.clone(), rule.to.clone(), count));
    }

    (updated, total_replacements, per_rule_replacements)
}

pub fn apply_replacements(original: &str, rules: &[ReplaceRule]) -> (String, usize) {
    let (updated, total_replacements, _) = apply_replacements_with_details(original, rules);
    (updated, total_replacements)
}
