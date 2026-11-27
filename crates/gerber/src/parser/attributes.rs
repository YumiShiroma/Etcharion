//! `%TO` object attributes and the set they bind to.

use super::*;

impl<'a> Parser<'a> {
    /// `%TO.<key>,<value>*%` attaches to every following object until `%TD*%`.
    ///
    /// The writer has to reproduce them, so they are kept. A change to the set
    /// drops the interned id, since the next primitive needs a new one.
    ///
    /// A malformed command is skipped and counted in
    /// [`ParseStats::attribute_errors`], like any other command this lenient
    /// reader cannot use.
    pub(super) fn object_attribute_command(&mut self, content: &[u8]) {
        if let Some(rest) = content.strip_prefix(b"TD") {
            self.delete_object_attributes(rest);
            return;
        }
        let Some(body) = content.strip_prefix(b"TO.") else {
            self.stats.attribute_errors += 1;
            return;
        };
        let Some(comma) = body.iter().position(|&byte| byte == b',') else {
            self.stats.attribute_errors += 1;
            return;
        };
        let name = body[..comma].trim_ascii();
        if name.is_empty() {
            self.stats.attribute_errors += 1;
            return;
        }
        let key = format!(".{}", String::from_utf8_lossy(name));
        // `.N` is a net name, not free-form metadata: the spec separates its
        // fields with commas and forbids a comma inside a field (a name that
        // needs one writes `\u002c`). Anything after the first field is another
        // net name the single-name model cannot hold, so the first is kept.
        let value = if key == ".N" {
            net_name_field(&body[comma + 1..])
        } else {
            String::from_utf8_lossy(&body[comma + 1..])
                .trim()
                .to_owned()
        };
        // An empty value is meaningful: `%TO.N,*%` means "no net".
        self.object_attributes.insert(key, value);
        self.attribute_code = None;
    }

    /// `%TD*%` clears the dictionary; `%TD.<key>*%` removes one entry.
    fn delete_object_attributes(&mut self, rest: &[u8]) {
        let rest = rest.strip_prefix(b".").unwrap_or(rest).trim_ascii();
        if rest.is_empty() {
            self.object_attributes.clear();
        } else {
            let key = format!(".{}", String::from_utf8_lossy(rest));
            self.object_attributes.remove(&key);
        }
        self.attribute_code = None;
    }

    /// Interns the pending object attributes and attaches them to the object
    /// that was just added.
    pub(super) fn bind_attributes(&mut self) {
        if self.object_attributes.is_empty() {
            return;
        }
        let id = match self.attribute_code {
            Some(id) => id,
            None => {
                let id = self.layer.intern_attributes(&self.object_attributes);
                self.attribute_code = Some(id);
                id
            }
        };
        let index = self.layer.objects.len();
        self.layer.assign_attributes(index.saturating_sub(1), id);
    }
}

/// The net name a `.N` value starts with, verbatim up to the field separator.
///
/// The Gerber attribute syntax separates fields with commas and represents a
/// comma inside a field as the Unicode escape `\u002c`; quotes are ordinary
/// characters. Both are therefore kept exactly as the file wrote them.
fn net_name_field(value: &[u8]) -> String {
    let end = value
        .iter()
        .position(|&byte| byte == b',')
        .unwrap_or(value.len());
    String::from_utf8_lossy(&value[..end]).trim().to_owned()
}
