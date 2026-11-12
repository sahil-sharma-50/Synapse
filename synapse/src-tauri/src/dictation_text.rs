//! Offline clean-up applied to a transcript before it is pasted: filler words,
//! spoken layout commands, and the user's own dictionary and snippets.
//!
//! Pure and table-tested, like `sentences.rs`. It runs on every dictation, with
//! no network and no model, so it must be instant and must never make a
//! transcript worse. Each rule is therefore narrow: when a phrase could be
//! ordinary speech ("we launched a new line of products") it is left alone.

use serde::{Deserialize, Serialize};

/// One dictionary entry. `from` is what the recogniser hears, `to` is what gets
/// typed. A multi-line `to` makes the entry a snippet ("my address").
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Replacement {
    pub from: String,
    pub to: String,
}

pub const MAX_REPLACEMENTS: usize = 200;
pub const MAX_FROM_CHARS: usize = 80;
pub const MAX_TO_CHARS: usize = 2000;

pub struct Rules<'a> {
    pub remove_fillers: bool,
    pub spoken_commands: bool,
    pub replacements: &'a [Replacement],
}

/// Hesitation sounds only. Words that carry meaning in some sentences ("like",
/// "so", "well", "ah") are deliberately absent.
const FILLERS: &[&str] = &["um", "umm", "uh", "uhh", "uhm", "er", "erm"];

pub fn clean(text: &str, rules: &Rules) -> String {
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if rules.remove_fillers {
        text = strip_fillers(&text);
    }
    if rules.spoken_commands {
        text = apply_spoken_commands(&text);
    }
    for replacement in rules.replacements {
        text = replace_phrase(&text, replacement.from.trim(), &replacement.to);
    }
    text.trim().to_string()
}

pub fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count()
}

fn core(token: &str) -> String {
    token.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn ends_clause(token: &str) -> bool {
    token.ends_with(['.', '!', '?', ',', ';', ':'])
}

fn ends_sentence(token: &str) -> bool {
    token.ends_with(['.', '!', '?'])
}

fn capitalize(token: &str) -> String {
    let mut done = false;
    token
        .chars()
        .flat_map(|c| {
            if !done && c.is_alphabetic() {
                done = true;
                c.to_uppercase().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

fn strip_fillers(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut capitalize_next = false;
    for token in text.split_whitespace() {
        if FILLERS.contains(&core(token).as_str()) {
            let starts_sentence = out.last().is_none_or(|previous| ends_sentence(previous));
            if starts_sentence {
                // "Um, I think" -> "I think": the next word now opens the sentence.
                capitalize_next = true;
            } else if ends_sentence(token) {
                // "I think, um. Next" -> "I think. Next": keep the full stop.
                let terminal = token.chars().last().unwrap_or('.');
                if let Some(previous) = out.last_mut() {
                    let trimmed = previous.trim_end_matches([',', ';', ':']).to_string();
                    *previous = format!("{trimmed}{terminal}");
                }
            }
            continue;
        }
        out.push(if capitalize_next {
            capitalize(token)
        } else {
            token.to_string()
        });
        capitalize_next = false;
    }
    out.join(" ")
}

/// "new line" and "new paragraph", only when the recogniser set the phrase off
/// as its own clause. That is how a spoken command comes back ("Hi Sam, new
/// line, thanks for…"); inside a sentence the words are just words.
fn apply_spoken_commands(text: &str) -> String {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut out = String::new();
    let mut capitalize_next = false;
    let mut after_break = true;
    let mut previous: Option<&str> = None;
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index];
        let command = tokens.get(index + 1).and_then(|next| {
            let opens_clause = previous.is_none_or(ends_clause);
            let is_bare = token.chars().all(char::is_alphanumeric);
            let closes_clause = ends_clause(next) || index + 2 == tokens.len();
            if !(opens_clause && is_bare && closes_clause && core(token) == "new") {
                return None;
            }
            match core(next).as_str() {
                "line" => Some("\n"),
                "paragraph" => Some("\n\n"),
                _ => None,
            }
        });
        if let Some(line_break) = command {
            out.push_str(line_break);
            after_break = true;
            capitalize_next = true;
            previous = None;
            index += 2;
            continue;
        }
        if !after_break {
            out.push(' ');
        }
        if capitalize_next {
            out.push_str(&capitalize(token));
        } else {
            out.push_str(token);
        }
        capitalize_next = false;
        after_break = false;
        previous = Some(token);
        index += 1;
    }
    out
}

/// Case-insensitive, whole-word replacement of `from` with `to`.
fn replace_phrase(text: &str, from: &str, to: &str) -> String {
    let needle: Vec<char> = from.chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let matches_at = |start: usize| -> Option<usize> {
        let mut position = start;
        let mut matched = 0;
        while matched < needle.len() {
            let lowered: Vec<char> = chars.get(position)?.to_lowercase().collect();
            if needle.get(matched..matched + lowered.len())? != lowered.as_slice() {
                return None;
            }
            matched += lowered.len();
            position += 1;
        }
        Some(position)
    };
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        let at_boundary = index == 0 || !chars[index - 1].is_alphanumeric();
        if at_boundary {
            if let Some(end) = matches_at(index) {
                if chars.get(end).is_none_or(|next| !next.is_alphanumeric()) {
                    out.push_str(to);
                    index = end;
                    continue;
                }
            }
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(replacements: &[Replacement]) -> Rules<'_> {
        Rules {
            remove_fillers: true,
            spoken_commands: true,
            replacements,
        }
    }

    fn entry(from: &str, to: &str) -> Replacement {
        Replacement {
            from: from.into(),
            to: to.into(),
        }
    }

    #[test]
    fn removes_hesitations_and_repairs_the_sentence_around_them() {
        for (input, expected) in [
            ("Um, I think we should go.", "I think we should go."),
            ("I think, uh, we should go.", "I think, we should go."),
            ("I um think so.", "I think so."),
            ("That works, um. Next point.", "That works. Next point."),
            ("Done. Uh, what about lunch?", "Done. What about lunch?"),
            (
                "The umbrella is under the summer house.",
                "The umbrella is under the summer house.",
            ),
            ("Um.", ""),
        ] {
            assert_eq!(clean(input, &rules(&[])), expected, "{input}");
        }
    }

    #[test]
    fn spoken_layout_commands_need_their_own_clause() {
        for (input, expected) in [
            (
                "Hi Sam, new line, thanks for the notes.",
                "Hi Sam,\nThanks for the notes.",
            ),
            (
                "First point. New paragraph. Second point.",
                "First point.\n\nSecond point.",
            ),
            ("That is all. New line.", "That is all."),
            (
                "We launched a new line of products.",
                "We launched a new line of products.",
            ),
            ("It is a new line.", "It is a new line."),
            ("Start a new paragraph, please.", "Start a new paragraph, please."),
        ] {
            assert_eq!(clean(input, &rules(&[])), expected, "{input}");
        }
    }

    #[test]
    fn dictionary_matches_whole_words_in_any_case() {
        let entries = [
            entry("sinapse", "Synapse"),
            entry("my email", "sam@example.com"),
            entry("sign off", "Best,\nSam"),
            entry("  ", "never"),
        ];
        for (input, expected) in [
            ("I use Sinapse daily.", "I use Synapse daily."),
            ("Reach me at My Email.", "Reach me at sam@example.com."),
            ("sinapses fire", "sinapses fire"),
            ("Thanks. Sign off", "Thanks. Best,\nSam"),
        ] {
            assert_eq!(clean(input, &rules(&entries)), expected, "{input}");
        }
    }

    #[test]
    fn every_rule_can_be_switched_off() {
        let off = Rules {
            remove_fillers: false,
            spoken_commands: false,
            replacements: &[],
        };
        assert_eq!(clean("Um,  hi. New line. Bye.", &off), "Um, hi. New line. Bye.");
    }

    #[test]
    fn counts_words_not_punctuation() {
        assert_eq!(count_words("Hello, world - it's me."), 4);
        assert_eq!(count_words("  "), 0);
    }
}
