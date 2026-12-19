//! Moving between the body and a header or footer takes a clear action (a double-click, a menu
//! command, Esc or Close), a wrong click says how instead, and the breaks are never locked.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use wordcraft_engine::{CaretPlace, Session};

use crate::WordApp;

type H = egui_kittest::Harness<'static, WordApp>;

fn harness(a: WordApp) -> H {
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut WordApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        a,
    );
    steps(&mut h, 8);
    h
}

fn app(text: &str) -> WordApp {
    WordApp::new(Session::new(wordcraft_doc::Document::from_text(text)), crate::Services::default())
}

fn steps(h: &mut H, n: usize) {
    for _ in 0..n {
        h.step();
    }
}

/// The screen point of (x, y) points on page 0.
fn at(h: &mut H, x: f32, y: f32) -> Pos2 {
    let page = h.state().canvas.page_rects[0];
    let s = h.state().canvas.scale;
    pos2(page.min.x + x * s, page.min.y + y * s)
}

/// `n` clicks in a row at `p` (two make a double-click), then a pause long enough that the next
/// click starts a new count.
fn clicks(h: &mut H, p: Pos2, n: usize) {
    h.event(Event::PointerMoved(p));
    for _ in 0..n {
        h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.step();
    }
    steps(h, 50);
}

fn place(h: &H) -> CaretPlace {
    h.state().session.caret_place()
}

fn hint(h: &H) -> Option<String> {
    h.state().canvas.hf_hint.as_ref().map(|(t, ..)| t.clone())
}

/// Page 0's text area: (left, top, bottom) in points.
fn body(h: &mut H) -> (f32, f32, f32) {
    let b = h.state_mut().session.layout().pages[0].body;
    (b.x, b.y, b.bottom())
}

#[test]
fn a_single_click_in_the_body_stays_in_the_header_and_says_how_to_leave() {
    let mut a = app("First line\nSecond line");
    a.run("insert.editHeader", json!({})).unwrap();
    let mut h = harness(a);
    assert_eq!(place(&h), CaretPlace::Header);
    let (x, top, _) = body(&mut h);
    let p = at(&mut h, x + 30.0, top + 20.0);
    clicks(&mut h, p, 1);
    assert_eq!(place(&h), CaretPlace::Header, "one click doesn't leave the header");
    assert_eq!(hint(&h).as_deref(), Some("You're editing the header. Double-click the text or press Esc to go back."));
    // The note fades by itself.
    steps(&mut h, 240);
    assert_eq!(hint(&h), None, "the note goes away by itself");
    clicks(&mut h, p, 2);
    assert_eq!(place(&h), CaretPlace::Body, "a double-click in the text leaves the header");
    assert_eq!(hint(&h), None);
}

#[test]
fn a_single_click_in_the_header_area_says_to_double_click() {
    let mut a = app("First line\nSecond line");
    // The whole page on screen, its footer area included.
    a.run("view.zoom", json!({"value": "onePage"})).unwrap();
    let mut h = harness(a);
    let (x, top, bottom) = body(&mut h);
    let p = at(&mut h, x + 30.0, top / 2.0);
    clicks(&mut h, p, 1);
    assert_eq!(place(&h), CaretPlace::Body, "one click in the header area doesn't enter it");
    assert_eq!(hint(&h).as_deref(), Some("Double-click to edit the header."));
    let p = at(&mut h, x + 30.0, bottom + 20.0);
    clicks(&mut h, p, 1);
    assert_eq!(place(&h), CaretPlace::Body);
    assert_eq!(hint(&h).as_deref(), Some("Double-click to edit the footer."));
    clicks(&mut h, p, 2);
    assert_eq!(place(&h), CaretPlace::Footer, "a double-click in the footer area enters it");
}

#[test]
fn a_double_click_below_the_text_is_not_the_footer() {
    let mut h = harness(app("Only one line"));
    let (x, top, bottom) = body(&mut h);
    let p = at(&mut h, x + 100.0, top + (bottom - top) * 0.8);
    clicks(&mut h, p, 2);
    assert_eq!(place(&h), CaretPlace::Body, "the empty space under the text is still the body");
}

#[test]
fn a_click_that_closes_a_menu_never_reaches_the_page() {
    let mut h = harness(app("First line\nSecond line"));
    let (x, top, _) = body(&mut h);
    let header_area = at(&mut h, x + 30.0, top / 2.0);
    let before = h.state().session.sel.clone();
    // A menu is open; the first click closes it, the second comes right after it in the header
    // area. Together they'd be a double-click there, but the first only closed the menu.
    let ctx = h.ctx.clone();
    egui::Popup::open_id(&ctx, egui::Id::new("some menu"));
    h.event(Event::PointerMoved(header_area));
    for _ in 0..2 {
        h.event(Event::PointerButton { pos: header_area, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        h.event(Event::PointerButton { pos: header_area, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.step();
        egui::Popup::close_all(&ctx);
    }
    steps(&mut h, 20);
    assert_eq!(place(&h), CaretPlace::Body, "no header entered through a menu-closing click");
    let _ = before;
}

#[test]
fn esc_leaves_the_header_even_with_text_selected() {
    let mut a = app("Body");
    a.run("insert.editHeader", json!({})).unwrap();
    a.run("text.insert", json!({"text": "Top line"})).unwrap();
    a.run("select.all", json!({})).unwrap();
    let mut h = harness(a);
    assert_eq!(place(&h), CaretPlace::Header);
    h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    steps(&mut h, 4);
    assert_eq!(place(&h), CaretPlace::Body);
}

/// A footnote or a text box in the body is not a header: no Header & Footer tab for them.
#[test]
fn the_header_tab_is_only_for_headers_and_footers() {
    let mut a = app("Body");
    a.run("references.footnote", json!({})).unwrap();
    assert!(!crate::ribbon::contextual_tabs(&a.session).contains(&"Header & Footer"));
    a.run("insert.editFooter", json!({})).unwrap();
    assert!(crate::ribbon::contextual_tabs(&a.session).contains(&"Header & Footer"));
}

/// A Breaks item's accessible name: its label, then its shortcut when it has one ("Page Ctrl+Enter").
fn is_item(name: &str, label: &str) -> bool {
    let name = name.trim();
    name == label || name.strip_prefix(label).is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

/// Every item of Layout › Breaks is enabled in a new document and in a header, and clicking
/// Page there puts the break in.
#[test]
fn every_break_is_enabled_in_a_new_document_and_in_a_header() {
    for in_header in [false, true] {
        let mut a = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        a.run("file.new", json!({})).unwrap();
        a.run("text.insert", json!({"text": "Hello"})).unwrap();
        if in_header {
            a.run("insert.editHeader", json!({})).unwrap();
        }
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(400.0, 600.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                for (label, kind) in crate::ribbon::BREAK_ITEMS {
                    crate::ribbon::break_item(ui, app, label, kind);
                }
            },
            a,
        );
        h.run_steps(2);
        for (label, _) in crate::ribbon::BREAK_ITEMS {
            let node = h.get_by(move |n: &egui_kittest::kittest::AccessKitNode<'_>| n.label().is_some_and(|l| is_item(&l, label)));
            assert!(!node.accesskit_node().is_disabled(), "{label} enabled (header: {in_header})");
        }
        h.get_by(|n: &egui_kittest::kittest::AccessKitNode<'_>| n.label().is_some_and(|l| is_item(&l, "Page"))).click();
        h.run_steps(2);
        let s = &h.state().session;
        let text = s.doc.plain_text(s.sel.focus.story);
        assert!(text.contains('\u{000C}'), "the page break went in (header: {in_header}): {text:?}");
    }
}

/// The group titles of Layout › Breaks put in their group's usual break: "Page Breaks" a page
/// break, "Section Breaks" a next-page section break.
#[test]
fn break_menu_titles_insert_their_break() {
    for (title, kind) in [("Page Breaks", "page"), ("Section Breaks", "nextPage")] {
        let mut a = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        a.run("file.new", json!({})).unwrap();
        a.run("text.insert", json!({"text": "Hello"})).unwrap();
        let sections = a.session.doc.sections().len();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(400.0, 200.0))
            .build_ui_state(move |ui, app: &mut WordApp| crate::ribbon::break_heading(ui, app, title, kind), a);
        h.run_steps(2);
        h.get_by(move |n: &egui_kittest::kittest::AccessKitNode<'_>| n.label().is_some_and(|l| l.trim() == title)).click();
        h.run_steps(2);
        let s = &h.state().session;
        if kind == "page" {
            assert!(s.doc.plain_text(s.sel.focus.story).contains('\u{000C}'), "{title} put in a page break");
        } else {
            assert_eq!(s.doc.sections().len(), sections + 1, "{title} put in a section break");
        }
    }
}
