//! Headers and footers by section: Link to Previous, section breaks, the header's position and
//! page-number formats act on the section of the page being edited.

use serde_json::{Value, json};
use wordcraft_doc::StoryRef;

use crate::Session;

fn run(s: &mut Session, id: &str, v: Value) -> Value {
    s.run(id, &v).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// Three sections, one page each ("S1", "S2", "S3"), the way Layout › Breaks › Next Page makes them.
fn three_sections() -> Session {
    let mut s = Session::new(wordcraft_doc::Document::new());
    run(&mut s, "text.insert", json!({"text": "S1"}));
    run(&mut s, "layout.break", json!({"kind": "nextPage"}));
    run(&mut s, "text.insert", json!({"text": "S2"}));
    run(&mut s, "layout.break", json!({"kind": "nextPage"}));
    run(&mut s, "text.insert", json!({"text": "S3"}));
    assert_eq!(s.layout().pages.len(), 3);
    s
}

fn shown(s: &mut Session, page: usize) -> Option<u32> {
    s.layout().pages.get(page).and_then(|p| p.header_story)
}

fn header_text(s: &Session, id: Option<u32>) -> String {
    id.map(|id| s.doc.plain_text(StoryRef::Part(id))).unwrap_or_default()
}

/// The text of the header that `page` shows.
fn shown_text(s: &mut Session, page: usize) -> String {
    let id = shown(s, page);
    header_text(s, id)
}

fn own_header(s: &Session, section: usize) -> Option<u32> {
    s.doc.sections().get(section).and_then(|(_, sp)| sp.headers.default)
}

/// A section break makes the section after it link to the previous one: no header of its own,
/// so it shows the earlier section's.
#[test]
fn a_section_break_starts_a_linked_section() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Head"}));
    run(&mut s, "insert.closeHeader", json!({}));
    let first = own_header(&s, 0).expect("section 1 has the header");
    assert_eq!(own_header(&s, 1), None);
    assert_eq!(own_header(&s, 2), None);
    for page in 0..3 {
        assert_eq!(shown(&mut s, page), Some(first), "page {page}");
    }
    // A break made after the header exists links the new section too.
    s.sel = crate::Selection::caret(s.doc.start_of(StoryRef::Body));
    run(&mut s, "layout.break", json!({"kind": "nextPage"}));
    assert_eq!(own_header(&s, 0), Some(first));
    assert_eq!(own_header(&s, 1), None);
}

/// Unlinking the third section's header gives it its own copy; the first two keep theirs, and
/// linking again goes back to what the section before shows.
#[test]
fn link_to_previous_acts_on_the_section_of_the_page_being_edited() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Head"}));
    run(&mut s, "insert.closeHeader", json!({}));
    let first = own_header(&s, 0).unwrap();

    // Page 3 shows section 1's header; the caret goes into it, and the state says it is linked.
    run(&mut s, "insert.editHeader", json!({"page": 2}));
    let st = run(&mut s, "hf.state", json!({}));
    assert_eq!((st["section"].as_u64(), st["linked"].as_bool(), st["canLink"].as_bool()), (Some(2), Some(true), Some(true)));

    // Unlink: section 3 gets its own copy of "Head"; sections 1 and 2 are untouched.
    let r = run(&mut s, "layout.linkToPrevious", json!({"value": false}));
    assert_eq!((r["linked"].as_bool(), r["section"].as_u64(), r["slot"].as_str()), (Some(false), Some(2), Some("default")));
    let third = own_header(&s, 2).expect("section 3 has its own header now");
    assert_ne!(third, first);
    assert_eq!(own_header(&s, 0), Some(first));
    assert_eq!(own_header(&s, 1), None, "section 2 is still linked to section 1");
    assert_eq!(header_text(&s, Some(third)), "Head");
    assert_eq!(s.sel.focus.story, StoryRef::Part(third), "the caret is in the section's own header");

    // Editing it changes page 3 only.
    run(&mut s, "text.insert", json!({"text": " Three"}));
    assert_eq!(shown_text(&mut s, 2), "Head Three");
    assert_eq!(shown_text(&mut s, 0), "Head");
    assert_eq!(shown_text(&mut s, 1), "Head");

    // Link again: section 3 shows section 2's (that is, section 1's) header.
    let r = run(&mut s, "layout.linkToPrevious", json!({"value": true}));
    assert_eq!(r["linked"].as_bool(), Some(true));
    assert_eq!(own_header(&s, 2), None);
    assert_eq!(shown(&mut s, 2), Some(first));

    // Without a value it toggles.
    let r = run(&mut s, "layout.linkToPrevious", json!({}));
    assert_eq!(r["linked"].as_bool(), Some(false));
}

/// There is no section before the first: it can't be linked, and the state says so.
#[test]
fn the_first_section_cannot_link_to_a_previous_one() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    assert_eq!(run(&mut s, "hf.state", json!({}))["canLink"].as_bool(), Some(false));
    assert!(s.run("layout.linkToPrevious", &json!({"value": true})).is_err());
}

/// The footer and the header link independently.
#[test]
fn headers_and_footers_link_separately() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Head"}));
    run(&mut s, "insert.closeHeader", json!({}));
    run(&mut s, "insert.editFooter", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Foot"}));
    run(&mut s, "insert.closeHeader", json!({}));
    run(&mut s, "insert.editFooter", json!({"page": 2}));
    run(&mut s, "layout.linkToPrevious", json!({"value": false}));
    let sections = s.doc.sections();
    assert!(sections[2].1.footers.default.is_some(), "the footer is section 3's own");
    assert_eq!(sections[2].1.headers.default, None, "the header still links");
}

/// Position, Different First Page and page-number formats act on the section of the page being
/// edited, not on the first section (the caret's block index in a header counts the header's paragraphs).
#[test]
fn header_commands_in_a_header_change_that_pages_section() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Head"}));
    run(&mut s, "insert.closeHeader", json!({}));
    let before = s.doc.sections()[0].1.header;

    run(&mut s, "insert.editHeader", json!({"page": 2}));
    run(&mut s, "hf.position", json!({"header": 20}));
    run(&mut s, "layout.differentFirstPage", json!({"value": true}));
    let sections = s.doc.sections();
    assert_eq!(sections[2].1.header, 20.0);
    assert!(sections[2].1.title_page);
    assert_eq!(sections[0].1.header, before, "section 1 is untouched");
    assert!(!sections[0].1.title_page && !sections[1].1.title_page);
}

/// Format Page Numbers keeps "Start at" unless it is given: the format alone doesn't clear it.
#[test]
fn page_number_format_keeps_the_start_unless_given() {
    let mut s = three_sections();
    run(&mut s, "layout.pageNumberFormat", json!({"start": 5}));
    assert_eq!(s.doc.last_section.page_num_start, Some(5));
    run(&mut s, "layout.pageNumberFormat", json!({"format": "lowerRoman"}));
    assert_eq!(s.doc.last_section.page_num_start, Some(5), "the start stays");
    run(&mut s, "layout.pageNumberFormat", json!({"start": null}));
    assert_eq!(s.doc.last_section.page_num_start, None, "null continues from the previous section");
}

/// Junk parameters are errors or ignored, never panics.
#[test]
fn link_to_previous_and_state_survive_junk() {
    let mut s = Session::new(wordcraft_doc::Document::new());
    for v in [json!({}), json!({"value": "x"}), json!({"footer": 3}), json!(null), json!([1, 2])] {
        let _ = s.run("layout.linkToPrevious", &v);
        let _ = s.run("hf.state", &v);
        let _ = s.run("hf.position", &v);
    }
}

/// Files saved before sections linked gave every section the first one's header: on open the
/// repeats become links, and every page still shows the same header.
#[test]
fn repeated_headers_open_as_links() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Head"}));
    run(&mut s, "insert.closeHeader", json!({}));
    let first = own_header(&s, 0).unwrap();
    // As an older version wrote it: every section names the same header.
    let ends: Vec<usize> = s.doc.sections().iter().map(|(e, _)| *e).collect();
    for end in ends {
        s.doc.section_mut(end).headers.default = Some(first);
    }
    assert_eq!((own_header(&s, 1), own_header(&s, 2)), (Some(first), Some(first)));
    s.doc.unlink_repeated_headers();
    assert_eq!((own_header(&s, 0), own_header(&s, 1), own_header(&s, 2)), (Some(first), None, None));
    s.touch();
    for page in 0..3 {
        assert_eq!(shown(&mut s, page), Some(first), "page {page}");
    }
    // A section with a header of its own keeps it, and the ones after it link to that one.
    run(&mut s, "insert.editHeader", json!({"page": 1}));
    run(&mut s, "layout.linkToPrevious", json!({"value": false}));
    let second = own_header(&s, 1).unwrap();
    assert_ne!(second, first, "section 2 has a header of its own");
    s.doc.section_mut(s.doc.body.len() - 1).headers.default = Some(second);
    s.doc.unlink_repeated_headers();
    assert_eq!((own_header(&s, 1), own_header(&s, 2)), (Some(second), None));
}

/// Next and Previous walk the sections, linked ones included, and wrap round.
#[test]
fn next_and_previous_visit_every_section() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Head"}));
    run(&mut s, "insert.editHeader", json!({"page": 2}));
    run(&mut s, "layout.linkToPrevious", json!({"value": false}));
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    let section = |s: &mut Session| run(s, "hf.state", json!({}))["section"].as_u64();
    assert_eq!(section(&mut s), Some(0));
    let first = own_header(&s, 0).unwrap();
    let third = own_header(&s, 2).unwrap();
    // Section 2 is linked: it shows section 1's header, and is visited.
    run(&mut s, "hf.next", json!({}));
    assert_eq!((section(&mut s), s.sel.focus.story), (Some(1), StoryRef::Part(first)));
    run(&mut s, "hf.next", json!({}));
    assert_eq!((section(&mut s), s.sel.focus.story), (Some(2), StoryRef::Part(third)));
    // Wraps round, and Previous goes back.
    run(&mut s, "hf.next", json!({}));
    assert_eq!(section(&mut s), Some(0));
    run(&mut s, "hf.previous", json!({}));
    assert_eq!(section(&mut s), Some(2));
    run(&mut s, "hf.previous", json!({}));
    assert_eq!(section(&mut s), Some(1));
    // In the body it is refused, not a panic.
    run(&mut s, "insert.closeHeader", json!({}));
    assert!(s.run("hf.next", &json!({})).is_err());
}

/// Next from a footer stays in the footers.
#[test]
fn next_in_a_footer_stays_in_footers() {
    let mut s = three_sections();
    run(&mut s, "insert.editFooter", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Foot"}));
    run(&mut s, "hf.next", json!({}));
    let StoryRef::Part(id) = s.sel.focus.story else { panic!("the caret left the footers") };
    assert_eq!(s.doc.parts.get(&id).map(|p| p.kind), Some(wordcraft_doc::PartKind::Footer));
}

/// Remove Header takes away the header the caret's section shows, in the sections linked to it
/// too; a section with a header of its own keeps it.
#[test]
fn remove_header_removes_the_one_the_section_shows() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Head"}));
    run(&mut s, "insert.editHeader", json!({"page": 2}));
    run(&mut s, "layout.linkToPrevious", json!({"value": false}));
    let first = own_header(&s, 0).unwrap();
    let third = own_header(&s, 2).unwrap();
    // From section 3's own header: only that one goes; the caret goes back to the text.
    run(&mut s, "insert.removeHeader", json!({}));
    assert_ne!(own_header(&s, 2), Some(third), "section 3's header is gone");
    assert_eq!(own_header(&s, 0), Some(first), "section 1's stays");
    assert_eq!(s.sel.focus.story, StoryRef::Body);
    assert_eq!(shown_text(&mut s, 2), "", "page 3 shows no header text");
    assert_eq!(shown_text(&mut s, 0), "Head");
    assert_eq!(shown_text(&mut s, 1), "Head");
}

/// With the caret in a linked section, the shared header is removed for all of them.
#[test]
fn remove_header_from_a_linked_section_removes_the_shared_one() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Head"}));
    run(&mut s, "insert.editHeader", json!({"page": 1}));
    run(&mut s, "insert.removeHeader", json!({}));
    for page in 0..3 {
        assert_eq!(shown(&mut s, page), None, "page {page}");
    }
}

/// The first page's header is removed alone when it is the one being edited.
#[test]
fn remove_first_page_header_alone() {
    let mut s = Session::new(wordcraft_doc::Document::new());
    run(&mut s, "text.insert", json!({"text": "One"}));
    run(&mut s, "insert.pageBreak", json!({}));
    run(&mut s, "text.insert", json!({"text": "Two"}));
    run(&mut s, "layout.differentFirstPage", json!({"value": true}));
    run(&mut s, "insert.editHeader", json!({"page": 1}));
    run(&mut s, "text.insert", json!({"text": "Default"}));
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Cover"}));
    assert!(s.doc.last_section.headers.first.is_some());
    run(&mut s, "insert.removeHeader", json!({}));
    assert!(s.doc.last_section.headers.first.is_none(), "the first page's header is gone");
    assert!(s.doc.last_section.headers.default.is_some(), "the default one stays");
    assert_eq!(s.sel.focus.story, StoryRef::Body);
}

/// `all` clears the headers and footers of every section: the Document Inspector's clean-up.
#[test]
fn remove_all_headers_and_footers_clears_every_section() {
    let mut s = three_sections();
    run(&mut s, "insert.editHeader", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Head"}));
    run(&mut s, "insert.editFooter", json!({"page": 0}));
    run(&mut s, "text.insert", json!({"text": "Foot"}));
    run(&mut s, "insert.editHeader", json!({"page": 2}));
    run(&mut s, "layout.linkToPrevious", json!({"value": false}));
    run(&mut s, "insert.closeHeader", json!({}));
    run(&mut s, "insert.removeHeader", json!({"all": true}));
    run(&mut s, "insert.removeFooter", json!({"all": true}));
    for (_, sp) in s.doc.sections() {
        assert_eq!((&sp.headers, &sp.footers), (&Default::default(), &Default::default()));
    }
}

/// The breaks are never greyed out: no command behind the Breaks menu, Insert › Page Break or
/// Ctrl+Enter is disabled, in a new document or anywhere else (the caret's place is no lock).
#[test]
fn break_commands_are_never_disabled() {
    let ids = ["layout.break", "insert.pageBreak", "text.pageBreak", "text.columnBreak", "insert.blankPage"];
    let enabled = |s: &Session| ids.iter().filter(|id| s.registry.get(id).is_none_or(|c| (c.enabled)(s).is_some())).copied().collect::<Vec<_>>();
    let mut s = Session::new(wordcraft_doc::Document::new());
    run(&mut s, "file.new", json!({}));
    assert_eq!(enabled(&s), Vec::<&str>::new(), "new document");
    run(&mut s, "insert.editHeader", json!({}));
    assert_eq!(enabled(&s), Vec::<&str>::new(), "in a header");
    run(&mut s, "insert.editFooter", json!({}));
    assert_eq!(enabled(&s), Vec::<&str>::new(), "in a footer");
    run(&mut s, "insert.closeHeader", json!({}));
    run(&mut s, "references.footnote", json!({}));
    assert_eq!(enabled(&s), Vec::<&str>::new(), "in a footnote");
}

/// Page and section breaks work wherever the caret is in the main text (a table cell and a
/// selection included), and a page break goes in wherever the caret is, a header included.
#[test]
fn breaks_run_in_the_body_in_tables_and_selections() {
    let kinds = ["page", "column", "textWrapping", "nextPage", "continuous", "evenPage", "oddPage"];
    for kind in kinds {
        let mut s = Session::new(wordcraft_doc::Document::new());
        run(&mut s, "text.insert", json!({"text": "abc def"}));
        run(&mut s, "select.all", json!({}));
        assert!(s.run("layout.break", &json!({"kind": kind})).is_ok(), "selection, {kind}");
    }
    for id in ["insert.pageBreak", "text.pageBreak"] {
        let mut s = Session::new(wordcraft_doc::Document::new());
        run(&mut s, "text.insert", json!({"text": "abc"}));
        assert!(s.run(id, &json!({})).is_ok(), "{id}");
        assert_eq!(s.layout().pages.len(), 2, "{id} starts a new page");
    }
    // A new document: the break makes page 2 and the section break section 2.
    let mut s = Session::new(wordcraft_doc::Document::new());
    run(&mut s, "file.new", json!({}));
    run(&mut s, "text.insert", json!({"text": "One"}));
    run(&mut s, "layout.break", json!({"kind": "page"}));
    assert_eq!(s.layout().pages.len(), 2);
    run(&mut s, "layout.break", json!({"kind": "nextPage"}));
    assert_eq!(s.doc.sections().len(), 2);
    // Inside a table cell: the page break goes in; a section break can't split a table.
    let mut s = Session::new(wordcraft_doc::Document::new());
    run(&mut s, "insert.table", json!({"rows": 2, "cols": 2}));
    assert!(s.run("layout.break", &json!({"kind": "page"})).is_ok(), "page break in a cell");
    assert!(s.run("layout.break", &json!({"kind": "nextPage"})).is_err());
    // In a header the page break is not locked either.
    let mut s = Session::new(wordcraft_doc::Document::new());
    run(&mut s, "insert.editHeader", json!({}));
    for id in ["insert.pageBreak", "text.pageBreak"] {
        assert!(s.run(id, &json!({})).is_ok(), "{id} in a header");
    }
    run(&mut s, "insert.closeHeader", json!({}));
    assert_eq!(s.caret_place(), crate::CaretPlace::Body);
    assert!(s.run("insert.pageBreak", &json!({})).is_ok());
}

/// Undo never drops the caret into a header or footer that the undone step didn't change: it
/// goes back to the body. Undoing typing in the header keeps it there, as in Word.
#[test]
fn undo_leaves_the_caret_in_a_header_only_when_the_header_changed() {
    let mut s = Session::new(wordcraft_doc::Document::from_text("Body text"));
    run(&mut s, "insert.editHeader", json!({}));
    run(&mut s, "text.insert", json!({"text": "Top"}));
    // A step taken from the header that changes the section, not the header's text.
    run(&mut s, "layout.differentOddEven", json!({"value": true}));
    run(&mut s, "insert.closeHeader", json!({}));
    run(&mut s, "text.insert", json!({"text": "more "}));
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.caret_place(), crate::CaretPlace::Body, "undoing body typing");
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.caret_place(), crate::CaretPlace::Body, "the header didn't change: the caret stays in the body");
    assert!(!s.doc.settings.even_odd_headers);
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.caret_place(), crate::CaretPlace::Header, "undoing the header's own typing goes back into it");
    run(&mut s, "edit.redo", json!({}));
    run(&mut s, "edit.redo", json!({}));
    assert_eq!(s.caret_place(), crate::CaretPlace::Body, "redoing the section change doesn't go into the untouched header");
    assert!(s.doc.settings.even_odd_headers);
}

/// A book (different odd & even pages): each chapter starts with a first page that shows its own
/// first-page header (the chapter's drawing) but has no first-page footer of its own, only the
/// cover's, inherited. The page number goes on its own side anyway: an odd chapter page takes the
/// odd footer, an even one the even footer, and the drawing stays. A section with a first-page
/// footer of its own (the cover) keeps it.
#[test]
fn chapter_first_pages_number_on_their_own_side_and_keep_the_drawing() {
    use wordcraft_doc::PartKind;
    let mut s = three_sections();
    let part = |s: &mut Session, kind: PartKind, text: &str| s.doc.add_part(kind, wordcraft_doc::Document::from_text(text).body.clone());
    let cover = part(&mut s, PartKind::Footer, "cover number");
    let odd = part(&mut s, PartKind::Footer, "odd number");
    let even = part(&mut s, PartKind::Footer, "even number");
    let drawing = part(&mut s, PartKind::Header, "drawing");
    let ends: Vec<usize> = s.doc.sections().iter().map(|(e, _)| *e).collect();
    s.doc.settings.even_odd_headers = true;
    for (k, end) in ends.iter().enumerate() {
        let sect = s.doc.section_mut(*end);
        sect.title_page = true;
        match k {
            0 => sect.footers.first = Some(cover),
            1 => {
                sect.footers.default = Some(odd);
                sect.footers.even = Some(even);
            }
            _ => sect.headers.first = Some(drawing),
        }
    }
    s.touch();
    let pages = s.layout().pages.clone();
    let text = |s: &Session, id: Option<u32>| header_text(s, id);
    assert_eq!(text(&s, pages[0].footer_story), "cover number", "the cover keeps its own first-page footer");
    assert_eq!(text(&s, pages[1].footer_story), "even number", "an even chapter page: the even footer");
    assert_eq!(text(&s, pages[2].footer_story), "odd number", "an odd chapter page: the odd footer");
    assert_eq!(text(&s, pages[2].header_story), "drawing", "and its drawing stays");
}
