//! Tests for the full reference pages that close the Help guide.
//!
//! The reference follows the sixteen guide topics, keeps the same block shape,
//! and must name every ribbon command and every real window title, so a command
//! or screen cannot be left out of the appendix without failing here.

use super::*;
use crate::windows::help_blocks::page;

/// The first index of the reference group in `HelpTopic::ALL`.
const REFERENCE_START: usize = 16;

fn reference_text(localizer: &Localizer) -> String {
    let mut text = String::new();
    for topic in HelpTopic::ALL[REFERENCE_START..].iter().copied() {
        text.push_str(&topic_text(localizer, topic));
        text.push(' ');
    }
    text.to_lowercase()
}

#[test]
fn the_reference_group_follows_the_sixteen_guide_topics() {
    assert_eq!(HelpTopic::ALL.len(), 53);
    for (index, topic) in HelpTopic::ALL.into_iter().enumerate() {
        let group = crate::windows::help_topics::facts(topic).group;
        if index < REFERENCE_START {
            assert!(
                !group.starts_with("help-group-ref-"),
                "{topic:?} left the guide"
            );
        } else {
            assert!(
                group.starts_with("help-group-ref-"),
                "{topic:?} is not in the reference"
            );
        }
    }
}

#[test]
fn every_ribbon_command_is_named_in_the_reference() {
    use crate::ribbon::RibbonAction;
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).unwrap();
        let text = reference_text(&localizer);
        for action in RibbonAction::ALL {
            let label = localizer.tr(action.label_key()).to_lowercase();
            assert!(
                text.contains(&label),
                "{locale}: ribbon command `{label}` is missing from the reference"
            );
        }
    }
}

/// The call sites that put a title on a real window, scanned from the sources.
fn window_title_keys() -> Vec<String> {
    const SINKS: [&str; 4] = [
        "window_above_chrome(",
        "sized_window(",
        "floating_window(",
        "preferences_frame(",
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rust(&root, &mut files);
    let mut keys = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file is readable");
        for sink in SINKS {
            let mut from = 0;
            while let Some(offset) = text[from..].find(sink) {
                let start = from + offset;
                let call = call_block(&text, start);
                let mut found = tr_keys(call);
                if found.is_empty()
                    && let Some(let_start) = text[..start].rfind("let title =")
                {
                    let end = text[let_start..]
                        .find(';')
                        .map_or(text.len(), |end| let_start + end);
                    found = tr_keys(&text[let_start..end]);
                }
                keys.extend(found);
                from = start + sink.len();
            }
        }
    }
    keys.sort();
    keys.dedup();
    keys
}

fn collect_rust(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rust(&path, out);
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.extension().is_some_and(|ext| ext == "rs")
            && name != "tests.rs"
            && !name.ends_with("_tests.rs")
        {
            out.push(path);
        }
    }
}

fn call_block(text: &str, start: usize) -> &str {
    let Some(open) = text[start..].find('(').map(|open| start + open) else {
        return &text[start..];
    };
    let mut depth = 0_i32;
    for (index, character) in text[open..].char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &text[start..=open + index];
                }
            }
            _ => {}
        }
    }
    &text[start..]
}

fn tr_keys(block: &str) -> Vec<String> {
    const TR_CALL: &str = ".tr\u{28}";
    let mut keys = Vec::new();
    let mut from = 0;
    while let Some(offset) = block[from..].find(TR_CALL) {
        let start = from + offset;
        let arguments = call_block(block, start);
        let mut rest = 0;
        while let Some(open) = arguments[rest..].find('"') {
            let begin = rest + open + 1;
            let Some(close) = arguments[begin..].find('"') else {
                break;
            };
            keys.push(arguments[begin..begin + close].to_owned());
            rest = begin + close + 1;
        }
        from = start + 4;
    }
    keys
}

#[test]
fn every_window_title_is_named_in_the_reference() {
    let keys = window_title_keys();
    assert!(keys.len() > 20);
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).unwrap();
        let text = reference_text(&localizer);
        for key in &keys {
            let title = localizer.tr(key).to_lowercase();
            let title = title.trim_end_matches('…').trim();
            assert!(
                text.contains(title),
                "{locale}: window `{title}` ({key}) is missing from the reference"
            );
        }
    }
}

#[test]
fn the_reference_pages_keep_the_block_shape() {
    for topic in HelpTopic::ALL[REFERENCE_START..].iter().copied() {
        let page = page(topic);
        assert!((2..=4).contains(&page.blocks.len()), "{topic:?}");
        for block in page.blocks {
            assert!(
                (2..=4).contains(&block.steps.len()),
                "{}: {} steps",
                block.title,
                block.steps.len()
            );
        }
    }
}
