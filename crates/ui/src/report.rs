//! The text of a problem report, built without a shell or a window.
//!
//! The report says what the program was doing without carrying the board: the
//! build identity, the system and GPU, the mode and view switches, the counts
//! the panels already show, the last lines of the startup log and the user's
//! own description. Every free text goes through [`Privacy::redact`], and a log
//! line that still carries a path is dropped rather than risk a customer
//! folder. The same text is copied, saved and encoded into the GitHub issue
//! URL, so what the preview shows is the whole payload.

use std::fmt::Write as _;

use crate::privacy::Privacy;

/// The line that introduces the log block.
const LOG_HEADER: &str = "Log, last ";
/// The line that introduces the recent actions.
const ACTIONS_HEADER: &str = "Recent actions:\n";
/// The line that introduces the user's text.
const PROBLEM_HEADER: &str = "Problem:\n";

/// How many startup-log lines a report carries.
pub(crate) const LOG_LINES: usize = 200;

/// Where the issue form opens.
pub(crate) const ISSUES_URL: &str = "https://github.com/yumi_shiroma/etcharion/issues/new";

/// The repository URL a log line may legitimately contain.
const REPOSITORY_URL: &str = "https://github.com/yumi_shiroma/etcharion";

/// The longest URL the report asks a browser to open.
///
/// Browsers and GitHub both stop accepting a prefilled issue well before a
/// megabyte, and a URL past a few thousand bytes is refused or mangled. The
/// description is kept when the log has to go: the person's words are the part
/// only they can supply.
pub(crate) const MAX_URL_BYTES: usize = 7_600;

/// Everything a report needs, filled from the shell.
#[derive(Clone, Debug, Default)]
pub(crate) struct ReportFacts {
    /// Release number this build settled on.
    pub(crate) version: String,
    /// Short git hash.
    pub(crate) commit: String,
    /// Date of that commit.
    pub(crate) date: String,
    /// `release` or `debug`.
    pub(crate) profile: String,
    /// Operating system and architecture, as the build names them.
    pub(crate) os: String,
    /// The adapter string About prints.
    pub(crate) gpu: String,
    /// The mode chip's short name: `CAM`, `DFM`, `Panel`, `Stencil`.
    pub(crate) mode: String,
    /// `source` or `panel`.
    pub(crate) document: String,
    /// The open document's display name, redacted before it is shown.
    pub(crate) document_name: String,
    /// Whether the document name is included at all.
    pub(crate) show_document_name: bool,
    /// Zoom relative to the fitted view, in percent.
    pub(crate) zoom_percent: u32,
    /// `mm` or `mil`.
    pub(crate) units: String,
    /// Board layers.
    pub(crate) layers: usize,
    /// Nets the connectivity pass found, or zero before it runs.
    pub(crate) nets: usize,
    /// Components.
    pub(crate) parts: usize,
    /// Objects on every layer.
    pub(crate) objects: usize,
    /// Findings in the current DFM report.
    pub(crate) findings: usize,
    /// Finding instances a waiver accepted.
    pub(crate) waived: usize,
    /// D-code labels on the board.
    pub(crate) labels_on: bool,
    /// Net names on the board.
    pub(crate) net_names_on: bool,
    /// Camera debug HUD.
    pub(crate) hud_on: bool,
    /// The tool-options strip under the ribbon.
    pub(crate) panel_strip_on: bool,
    /// The last finished actions, newest last.
    pub(crate) actions: Vec<String>,
    /// The startup log's last lines, newest last.
    pub(crate) log: Vec<String>,
    /// The user's free text.
    pub(crate) description: String,
    /// The folder list the session must hide.
    pub(crate) privacy: Privacy,
}

/// The report text the preview shows and the clipboard receives.
#[must_use]
pub(crate) fn report_text(facts: &ReportFacts) -> String {
    let mut text = String::new();
    let _ = writeln!(
        text,
        "Etcharion {} · {} · {} · {}",
        facts.version, facts.commit, facts.date, facts.profile
    );
    let _ = writeln!(
        text,
        "OS: {} · GPU: {} · {}",
        facts.os,
        gpu_backend(&facts.gpu),
        facts.gpu
    );
    let mut mode = format!("Mode: {} · document: {}", facts.mode, facts.document);
    if facts.show_document_name {
        let name = facts.privacy.redact(&facts.document_name);
        let name = name.trim();
        if !name.is_empty() {
            let _ = write!(mode, " ({name})");
        }
    }
    let _ = writeln!(
        mode,
        " · zoom {} % · units: {}",
        facts.zoom_percent, facts.units
    );
    text.push_str(&mode);
    let _ = writeln!(
        text,
        "Board: {} layers · {} nets · {} parts · {} objects · {} findings ({} waived)",
        count(facts.layers),
        count(facts.nets),
        count(facts.parts),
        count(facts.objects),
        count(facts.findings),
        count(facts.waived)
    );
    let _ = writeln!(
        text,
        "View: labels {} · net names {} · HUD {} · panel strip {}",
        state(facts.labels_on),
        state(facts.net_names_on),
        state(facts.hud_on),
        state(facts.panel_strip_on)
    );

    let _ = writeln!(text, "Recent actions:");
    let actions = facts
        .actions
        .iter()
        .rev()
        .take(20)
        .map(|action| facts.privacy.redact(action))
        .filter(|action| !carries_path(action))
        .collect::<Vec<_>>();
    if actions.is_empty() {
        let _ = writeln!(text, "none");
    } else {
        for action in actions.into_iter().rev() {
            let _ = writeln!(text, "- {}", action.trim());
        }
    }

    let lines = kept_log(facts);
    let _ = writeln!(text, "{LOG_HEADER}{} lines:", lines.len());
    for line in &lines {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(PROBLEM_HEADER);
    text.push_str(facts.privacy.redact(&facts.description).trim());
    text
}

/// The prefilled issue URL, keeping the description and dropping log lines.
///
/// A browser refuses a URL past its own limit, so when the text is too long the
/// log loses lines from its oldest end first. If even the description alone is
/// too long, it is cut at a character boundary, never in the middle of one.
#[must_use]
pub(crate) fn issue_url(title: &str, body: &str, limit: usize) -> String {
    let prefix = format!("{ISSUES_URL}?title={}&body=", encode(title));
    let budget = limit.saturating_sub(prefix.len());
    if encode(body).len() <= budget {
        return format!("{prefix}{}", encode(body));
    }
    // The actions are the first thing to lose: the log and the person's own
    // words say more about a failure than "a command ran".
    let body = without_actions(body);
    if encode(&body).len() <= budget {
        return format!("{prefix}{}", encode(&body));
    }

    if let Some((head, lines, tail)) = split_log(&body) {
        let mut kept = lines;
        while !kept.is_empty() {
            kept.pop();
            let attempt = with_lines(&head, &kept, &tail);
            if encode(&attempt).len() <= budget {
                return format!("{prefix}{}", encode(&attempt));
            }
        }
        let without_log = without_log_lines(&head, &tail);
        if encode(&without_log).len() <= budget {
            return format!("{prefix}{}", encode(&without_log));
        }
        if let Some(description) = without_log.split_once(PROBLEM_HEADER) {
            let fitted = fit_description(prefix.len(), limit, description.0, description.1);
            return format!("{prefix}{}", encode(&fitted));
        }
    }

    // The structure is not the one the builder writes: keep the URL usable
    // and valid UTF-8 even for a caller that handed us arbitrary text.
    let fitted = truncate_encoded(&body, budget);
    format!("{prefix}{}", encode(&fitted))
}

/// The log lines after redaction, with a path-carrying line dropped.
fn kept_log(facts: &ReportFacts) -> Vec<String> {
    let mut kept = facts
        .log
        .iter()
        .map(|line| facts.privacy.redact(line))
        .filter(|line| !carries_path(line))
        .collect::<Vec<_>>();
    let extra = kept.len().saturating_sub(LOG_LINES);
    if extra > 0 {
        kept.drain(..extra);
    }
    kept
}

/// Whether a line carries a slash or backslash outside a known URL.
fn carries_path(line: &str) -> bool {
    line.match_indices(['/', '\\']).any(|(index, _)| {
        ![REPOSITORY_URL, ISSUES_URL].iter().any(|url| {
            let mut from = 0;
            while let Some(offset) = line[from..].find(url) {
                let start = from + offset;
                if index > start && index < start + url.len() {
                    return true;
                }
                from = start + url.len();
            }
            false
        })
    })
}

/// The backend named in an adapter string, for the line's first field.
///
/// The adapter About prints is `name [backend, driver]`; the report names the
/// backend before the whole string so a reader sees Vulkan or DX12 even when
/// the driver text is long.
fn gpu_backend(adapter: &str) -> &str {
    adapter
        .split_once('[')
        .and_then(|(_, rest)| rest.split(',').next())
        .map(str::trim)
        .filter(|backend| !backend.is_empty())
        .unwrap_or("unknown")
}

/// An integer with a thin space between thousands, as the panels read it.
fn count(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(character);
    }
    out
}

/// `on` or `off`, the view line's two words.
const fn state(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// Splits the builder's body into the log header, the log lines and the tail.
/// The body with the recent-actions block removed.
fn without_actions(body: &str) -> String {
    let Some(start) = body.find(ACTIONS_HEADER) else {
        return body.to_owned();
    };
    let line_start = body[..start].rfind('\n').map_or(0, |index| index + 1);
    let Some(end) = body[start..].find(LOG_HEADER).map(|offset| start + offset) else {
        return body.to_owned();
    };
    format!("{}{}", &body[..line_start], &body[end..])
}

fn split_log(body: &str) -> Option<(String, Vec<String>, String)> {
    let start = body.find(LOG_HEADER)?;
    let line_start = body[..start].rfind('\n').map_or(0, |index| index + 1);
    let header_end = start + body[start..].find('\n')? + 1;
    let problem = header_end + body[header_end..].find(PROBLEM_HEADER)?;
    Some((
        body[..line_start].to_owned(),
        body[header_end..problem]
            .lines()
            .map(str::to_owned)
            .collect(),
        body[problem..].to_owned(),
    ))
}

/// The body with the log header and the given lines.
fn with_lines(head: &str, lines: &[String], tail: &str) -> String {
    let mut text = String::new();
    text.push_str(head);
    let _ = writeln!(text, "{LOG_HEADER}{} lines:", lines.len());
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(tail);
    text
}

/// The body with the log block removed entirely.
fn without_log_lines(head: &str, tail: &str) -> String {
    format!("{head}{tail}")
}

/// The body with the description cut to fit, at a character boundary.
fn fit_description(prefix_len: usize, limit: usize, head: &str, description: &str) -> String {
    let mut encoded = prefix_len + encode(&format!("{head}{PROBLEM_HEADER}")).len();
    let mut end = 0;
    for (index, character) in description.char_indices() {
        let width = encode_char_len(character);
        if encoded + width > limit {
            break;
        }
        encoded += width;
        end = index + character.len_utf8();
    }
    format!("{head}{PROBLEM_HEADER}{}", &description[..end])
}

/// Cuts arbitrary text to the UTF-8 boundary a URL budget allows.
fn truncate_encoded(text: &str, budget: usize) -> String {
    let mut used = 0;
    let mut end = 0;
    for (index, character) in text.char_indices() {
        let width = encode_char_len(character);
        if used + width > budget {
            break;
        }
        used += width;
        end = index + character.len_utf8();
    }
    text[..end].to_owned()
}

/// Percent-encodes a query value: unreserved bytes stay, everything is `%XX`.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// The encoded width of one character.
fn encode_char_len(character: char) -> usize {
    if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '~') {
        1
    } else {
        character.len_utf8() * 3
    }
}

/// A folder list for tests and callers that already hold the folders.
#[cfg(test)]
fn privacy(roots: &[&str]) -> Privacy {
    Privacy::new(
        false,
        roots
            .iter()
            .map(std::path::PathBuf::from)
            .collect::<Vec<_>>(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> ReportFacts {
        ReportFacts {
            version: "0.0.1067".to_owned(),
            commit: "9d3d6e1".to_owned(),
            date: "2026-12-02".to_owned(),
            profile: "release".to_owned(),
            os: "Linux (x86_64)".to_owned(),
            gpu: "NVIDIA GeForce 940M [Vulkan, 580.196.07]".to_owned(),
            mode: "CAM".to_owned(),
            document: "source".to_owned(),
            document_name: "customer-board.gbr".to_owned(),
            show_document_name: false,
            zoom_percent: 284,
            units: "mm".to_owned(),
            layers: 11,
            nets: 368,
            parts: 212,
            objects: 1234,
            findings: 5,
            waived: 2,
            labels_on: true,
            net_names_on: false,
            hud_on: true,
            panel_strip_on: false,
            actions: vec!["opened a document".to_owned(), "command: Delete".to_owned()],
            log: vec!["gpu: adapter ready".to_owned()],
            description: "The preview flickers when I zoom.".to_owned(),
            privacy: Privacy::default(),
        }
    }

    #[test]
    fn the_text_names_the_build_mode_counts_and_description() {
        let text = report_text(&facts());
        assert!(text.starts_with("Etcharion 0.0.1067 · 9d3d6e1 · 2026-12-02 · release"));
        assert!(text.contains("Mode: CAM · document: source · zoom 284 % · units: mm"));
        assert!(text.contains(
            "Board: 11 layers · 368 nets · 212 parts · 1 234 objects · 5 findings (2 waived)"
        ));
        assert!(text.contains("View: labels on · net names off · HUD on · panel strip off"));
        assert!(text.contains("Recent actions:\n- opened a document\n- command: Delete\n"));
        assert!(text.contains("Log, last 1 lines:"));
        assert!(text.contains("The preview flickers when I zoom."));
        assert!(text.contains("GPU: Vulkan · NVIDIA GeForce 940M"));
    }

    #[test]
    fn the_log_block_counts_the_lines_it_carries() {
        let mut facts = facts();
        facts.log = (0..5).map(|line| format!("step {line}")).collect();
        let text = report_text(&facts);
        assert!(text.contains("Log, last 5 lines:"), "{text}");
    }

    #[test]
    fn the_document_name_is_off_until_the_checkbox_is_on() {
        let mut facts = facts();
        assert!(!report_text(&facts).contains("customer-board.gbr"));
        facts.show_document_name = true;
        assert!(report_text(&facts).contains("(customer-board.gbr)"));
    }

    #[test]
    fn a_private_path_is_redacted_and_a_path_only_log_line_is_dropped() {
        let mut facts = facts();
        facts.privacy = privacy(&["/home/ann"]);
        facts.description = "It fails in /home/ann/jobs/board.gbr".to_owned();
        facts.log = vec![
            "config: /home/ann/jobs/board.gbr".to_owned(),
            "gpu: adapter ready".to_owned(),
        ];
        let text = report_text(&facts);
        assert!(!text.contains("/home/ann"), "{text}");
        assert!(text.contains(crate::privacy::PRIVATE_JOB), "{text}");
        assert!(text.contains("gpu: adapter ready"), "{text}");
        assert!(!text.contains("config:"), "the path-only line survived");
    }

    #[test]
    fn the_issue_url_encodes_the_body_and_drops_log_lines_before_the_text() {
        let mut facts = facts();
        facts.description = "It fails & flickers".to_owned();
        facts.log = (0..200)
            .map(|index| format!("line {index} {index}"))
            .collect();
        let text = report_text(&facts);
        let url = issue_url("Problem report", &text, 700);
        assert!(url.len() <= 700, "the URL is {} bytes", url.len());
        assert!(url.starts_with(ISSUES_URL), "{url}");
        assert!(url.contains("title=Problem%20report"), "{url}");
        assert!(url.contains("body="), "{url}");
        assert!(url.contains("It%20fails%20%26%20flickers"), "{url}");

        let body = percent_decode(url.split_once("body=").expect("a body").1);
        assert!(body.contains("It fails & flickers"), "{body}");
        assert!(!body.contains("line 199"), "{body}");
    }

    #[test]
    fn a_long_url_cuts_at_a_character_boundary() {
        let mut facts = facts();
        facts.description = "проблема ".repeat(1_500);
        let text = report_text(&facts);
        let url = issue_url("Проблема", &text, 900);
        assert!(url.len() <= 900, "the URL is {} bytes", url.len());
        let body = percent_decode(url.split_once("body=").expect("a body").1);
        assert!(body.contains("Problem:"), "{body}");
        assert!(!body.contains('\u{FFFD}'), "the cut broke a character");
    }

    #[test]
    fn the_log_reader_takes_the_tail_without_rewriting_the_file() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("startup.log");
        std::fs::write(&path, "one\ntwo\nthree\nfour\n").expect("a sample log");
        let before = std::fs::read_to_string(&path).expect("the sample");
        assert_eq!(
            crate::startup::last_lines_at(&path, 2),
            Some(vec!["three".to_owned(), "four".to_owned()])
        );
        assert_eq!(
            std::fs::read_to_string(&path).expect("the sample"),
            before,
            "the reader rewrote the log"
        );
        assert_eq!(
            crate::startup::last_lines_at(&folder.path().join("missing.log"), 3),
            None
        );
    }

    /// Decodes the `%XX` form the URL builder writes, for assertions.
    fn percent_decode(text: &str) -> String {
        let bytes = text.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut index = 0;
        while index < bytes.len() {
            if bytes[index] == b'%' && index + 2 < bytes.len() {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    index += 3;
                    continue;
                }
            }
            out.push(bytes[index]);
            index += 1;
        }
        String::from_utf8(out).expect("the URL body is UTF-8")
    }
}
