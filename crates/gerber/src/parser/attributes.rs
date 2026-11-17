//! `%TO` object attributes and the set they bind to.

use super::*;

impl<'a> Parser<'a> {
    /// `%TO.<key>,<value>*%` attaches to every following object until `%TD*%`.
    ///
    /// The writer has to reproduce them, so they are kept. A change to the set
    /// drops the interned id, since the next primitive needs a new one.
    pub(super) fn object_attribute_command(&mut self, content: &[u8]) {
        if content == b"TD" || content.starts_with(b"TD*") {
            self.object_attributes.clear();
            self.attribute_code = None;
            return;
        }
        let Some(body) = content.strip_prefix(b"TO.") else {
            return;
        };
        let Some(comma) = body.iter().position(|&byte| byte == b',') else {
            return;
        };
        let key = format!(".{}", String::from_utf8_lossy(&body[..comma]).trim());
        let value = String::from_utf8_lossy(&body[comma + 1..])
            .trim()
            .to_owned();
        // An empty value is meaningful: `%TO.N,*%` means "no net".
        if !key.is_empty() {
            self.object_attributes.insert(key, value);
            self.attribute_code = None;
        }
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
