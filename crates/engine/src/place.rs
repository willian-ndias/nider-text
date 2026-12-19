//! Where the caret is: the one answer the menus, the commands, the Header & Footer tab and the
//! canvas's messages go by, so none of them can disagree about it.

use wordcraft_doc::{Document, PartKind, StoryRef};

use crate::Session;

/// The kind of story the caret is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaretPlace {
    /// The main text (a table cell in it included).
    Body,
    Header,
    Footer,
    Footnote,
    Endnote,
    Comment,
    /// A text box (or WordArt); `in_header_footer` when the box sits in a header or footer.
    TextBox {
        in_header_footer: bool,
    },
}

impl CaretPlace {
    /// Editing a header or footer, or a text box inside one: the body is dimmed and the
    /// Header & Footer tab is shown.
    pub fn is_header_footer(self) -> bool {
        matches!(self, CaretPlace::Header | CaretPlace::Footer | CaretPlace::TextBox { in_header_footer: true })
    }

    /// The main text.
    pub fn is_body(self) -> bool {
        self == CaretPlace::Body
    }
}

/// The place of `story` in `doc`. A story the document no longer has counts as the body: the
/// selection is clamped back there.
pub fn place_of(doc: &Document, story: StoryRef) -> CaretPlace {
    let StoryRef::Part(id) = story else { return CaretPlace::Body };
    match doc.parts.get(&id).map(|p| p.kind) {
        Some(PartKind::Header) => CaretPlace::Header,
        Some(PartKind::Footer) => CaretPlace::Footer,
        Some(PartKind::Footnote) => CaretPlace::Footnote,
        Some(PartKind::Endnote) => CaretPlace::Endnote,
        Some(PartKind::Comment) => CaretPlace::Comment,
        Some(PartKind::TextBox) => {
            let host = doc.text_box_anchor(id).map(|p| p.story);
            let in_header_footer = host.is_some_and(|h| matches!(place_of_part_kind(doc, h), Some(PartKind::Header | PartKind::Footer)));
            CaretPlace::TextBox { in_header_footer }
        }
        None => CaretPlace::Body,
    }
}

fn place_of_part_kind(doc: &Document, story: StoryRef) -> Option<PartKind> {
    match story {
        StoryRef::Part(id) => doc.parts.get(&id).map(|p| p.kind),
        StoryRef::Body => None,
    }
}

impl Session {
    /// Where the caret is.
    pub fn caret_place(&self) -> CaretPlace {
        place_of(&self.doc, self.sel.focus.story)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_new_document_puts_the_caret_in_the_body() {
        let s = Session::new(Document::new());
        assert_eq!(s.caret_place(), CaretPlace::Body);
        let mut s = Session::new(Document::new());
        s.run("file.new", &json!({})).unwrap();
        assert_eq!(s.caret_place(), CaretPlace::Body);
    }

    #[test]
    fn each_story_has_its_own_place() {
        let mut s = Session::new(Document::from_text("Text"));
        s.run("insert.editHeader", &json!({})).unwrap();
        assert_eq!(s.caret_place(), CaretPlace::Header);
        assert!(s.caret_place().is_header_footer());
        s.run("insert.editFooter", &json!({})).unwrap();
        assert_eq!(s.caret_place(), CaretPlace::Footer);
        s.run("insert.closeHeader", &json!({})).unwrap();
        assert_eq!(s.caret_place(), CaretPlace::Body);
        s.run("references.footnote", &json!({})).unwrap();
        assert_eq!(s.caret_place(), CaretPlace::Footnote);
        assert!(!s.caret_place().is_header_footer(), "a note is not a header");
        s.run("insert.closeHeader", &json!({})).unwrap();
        s.run("insert.textBox", &json!({"text": "Box"})).unwrap();
        assert_eq!(s.caret_place(), CaretPlace::TextBox { in_header_footer: false });
        assert!(!s.caret_place().is_header_footer(), "a text box in the body is not a header");
    }
}
