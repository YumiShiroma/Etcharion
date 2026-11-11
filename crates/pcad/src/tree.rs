//! The S-expression tree.

use crate::PcadError;

/// One node of the tree: a bare word or a parenthesised list.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// A bare word, a number or a quoted string without its quotes.
    Atom(String),
    /// A parenthesised list; the first item is usually the record name.
    List(Vec<Node>),
}

impl Node {
    /// The text of an atom, or `None` for a list.
    #[must_use]
    pub fn atom(&self) -> Option<&str> {
        match self {
            Self::Atom(text) => Some(text),
            Self::List(_) => None,
        }
    }

    /// The items of a list, or `None` for an atom.
    #[must_use]
    pub fn items(&self) -> Option<&[Node]> {
        match self {
            Self::Atom(_) => None,
            Self::List(items) => Some(items),
        }
    }

    /// The `index`-th item of a list, as a number.
    #[must_use]
    pub fn number(&self, index: usize) -> Option<f64> {
        self.items()?.get(index)?.atom()?.parse().ok()
    }
}

/// Parses the text into top-level nodes.
///
/// # Errors
///
/// Returns [`PcadError::Unbalanced`] or [`PcadError::Unterminated`] when the text
/// cannot be read as a list of balanced lists.
pub fn parse(text: &str) -> Result<Vec<Node>, PcadError> {
    let mut stack: Vec<Vec<Node>> = vec![Vec::new()];
    let mut line = 1usize;
    let mut chars = text.chars().peekable();
    let mut word = String::new();

    let flush = |stack: &mut Vec<Vec<Node>>, word: &mut String| {
        if !word.is_empty()
            && let Some(top) = stack.last_mut()
        {
            top.push(Node::Atom(std::mem::take(word)));
        }
    };

    while let Some(character) = chars.next() {
        match character {
            '\n' => {
                line += 1;
                flush(&mut stack, &mut word);
            }
            '(' => {
                flush(&mut stack, &mut word);
                stack.push(Vec::new());
            }
            ')' => {
                flush(&mut stack, &mut word);
                if stack.len() < 2 {
                    return Err(PcadError::Unbalanced(line));
                }
                let items = stack.pop().unwrap_or_default();
                if let Some(top) = stack.last_mut() {
                    top.push(Node::List(items));
                }
            }
            '"' => {
                flush(&mut stack, &mut word);
                let mut text = String::new();
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\n') => line += 1,
                        Some(other) => text.push(other),
                        None => return Err(PcadError::Unterminated(line)),
                    }
                }
                if let Some(top) = stack.last_mut() {
                    top.push(Node::Atom(text));
                }
            }
            c if c.is_whitespace() => flush(&mut stack, &mut word),
            other => word.push(other),
        }
    }
    flush(&mut stack, &mut word);
    if stack.len() != 1 {
        return Err(PcadError::Unbalanced(line));
    }
    Ok(stack.pop().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_list_keeps_its_words() {
        let parsed = parse("(asciiVersion 3 0)\n(fileUnits mm)");
        assert!(parsed.is_ok(), "{parsed:?}");
        let nodes = parsed.unwrap_or_default();
        assert_eq!(nodes.len(), 2);
        let first = nodes[0].items().unwrap_or_default();
        assert_eq!(first[0].atom(), Some("asciiVersion"));
        assert_eq!(nodes[0].number(1), Some(3.0));
        assert_eq!(nodes[1].number(0), None);
    }

    #[test]
    fn a_quoted_string_is_one_atom() {
        let parsed = parse("(program \"P-CAD 2006 PCB\" \"19.02\")");
        assert!(parsed.is_ok(), "{parsed:?}");
        let nodes = parsed.unwrap_or_default();
        let items = nodes[0].items().unwrap_or_default();
        assert_eq!(items[1].atom(), Some("P-CAD 2006 PCB"));
        assert_eq!(items[2].atom(), Some("19.02"));
    }

    #[test]
    fn unbalance_is_reported() {
        assert_eq!(parse("(asciiVersion 3"), Err(PcadError::Unbalanced(1)));
        assert_eq!(parse(")"), Err(PcadError::Unbalanced(1)));
    }
}
