//! Page setup: an optional grid of equal page cells over the one canvas. These tests cover which
//! values are accepted, which refusals name their field, the orientation derived from the size,
//! and the undoable `set_page_setup` command. The setup is not settings: copies, snapshots and
//! restores carry it, and a refused setup refuses the whole transaction.

use std::error::Error;

use chemifree_domain::document::{Change, Command, Document, DocumentId, Outcome};
use chemifree_domain::page_setup::{
    Orientation, PageMargins, PageOrigin, PageSetup, PageSize, Preset,
};
use chemifree_domain::settings::SettingsEdit;

type TestResult = Result<(), Box<dyn Error>>;

const NO_MARGINS: PageMargins = PageMargins {
    top: 0.0,
    right: 0.0,
    bottom: 0.0,
    left: 0.0,
};

const MARGINS_36_PT: PageMargins = PageMargins {
    top: 36.0,
    right: 36.0,
    bottom: 36.0,
    left: 36.0,
};

const NO_ORIGIN: PageOrigin = PageOrigin { x: 0.0, y: 0.0 };

/// A custom page of `width` by `height` pt with no margins, one column and one row at the
/// origin, so that each case varies only the field it names.
fn custom_page(width: f64, height: f64) -> PageSetup {
    PageSetup {
        preset: Preset::Custom,
        size_pt: PageSize { width, height },
        margins_pt: NO_MARGINS,
        origin_pt: NO_ORIGIN,
        columns: 1,
        rows: 1,
    }
}

/// A4 portrait with 36 pt margins, the default for a new page setup.
fn a4_portrait() -> PageSetup {
    PageSetup {
        preset: Preset::A4,
        margins_pt: MARGINS_36_PT,
        ..custom_page(595.2756, 841.8898)
    }
}

/// US Letter portrait with 36 pt margins.
fn letter_portrait() -> PageSetup {
    PageSetup {
        preset: Preset::Letter,
        margins_pt: MARGINS_36_PT,
        ..custom_page(612.0, 792.0)
    }
}

fn document_id(value: &str) -> Result<DocumentId, Box<dyn Error>> {
    DocumentId::parse(value).ok_or_else(|| format!("{value} is not a document id").into())
}

fn new_document() -> Result<Document, Box<dyn Error>> {
    let document = Document::new(document_id("doc-page-setup")?, "Page setup")?;
    Ok(document)
}

fn set_page_setup(setup: Option<PageSetup>) -> Command {
    Command::SetPageSetup(setup)
}

#[test]
fn valid_page_setups_are_accepted() {
    let cases = [
        (
            "A4 portrait",
            PageSetup {
                preset: Preset::A4,
                ..custom_page(595.2756, 841.8898)
            },
        ),
        (
            "A4 landscape",
            PageSetup {
                preset: Preset::A4,
                ..custom_page(841.8898, 595.2756)
            },
        ),
        (
            "A4 0.01 pt wider than the named size",
            PageSetup {
                preset: Preset::A4,
                ..custom_page(595.2856, 841.8898)
            },
        ),
        (
            "Letter portrait",
            PageSetup {
                preset: Preset::Letter,
                ..custom_page(612.0, 792.0)
            },
        ),
        (
            "Letter landscape",
            PageSetup {
                preset: Preset::Letter,
                ..custom_page(792.0, 612.0)
            },
        ),
        ("the smallest custom page", custom_page(72.0, 72.0)),
        ("the largest custom page", custom_page(14_400.0, 14_400.0)),
        (
            "margins 0.001 pt short of the width and of the height",
            PageSetup {
                margins_pt: PageMargins {
                    top: 395.999,
                    right: 311.999,
                    bottom: 396.0,
                    left: 300.0,
                },
                ..custom_page(612.0, 792.0)
            },
        ),
        (
            "64 columns and one row",
            PageSetup {
                columns: 64,
                ..custom_page(72.0, 72.0)
            },
        ),
        (
            "one column and 64 rows",
            PageSetup {
                rows: 64,
                ..custom_page(72.0, 72.0)
            },
        ),
        (
            "16 columns by 16 rows, which is 256 cells",
            PageSetup {
                columns: 16,
                rows: 16,
                ..custom_page(72.0, 72.0)
            },
        ),
        (
            "an origin of -100000 pt on both axes",
            PageSetup {
                origin_pt: PageOrigin {
                    x: -100_000.0,
                    y: -100_000.0,
                },
                ..custom_page(72.0, 72.0)
            },
        ),
        (
            "two columns ending exactly at 100000 pt across",
            PageSetup {
                columns: 2,
                origin_pt: PageOrigin {
                    x: 98_776.0,
                    y: 0.0,
                },
                ..custom_page(612.0, 792.0)
            },
        ),
        (
            "one row ending exactly at 100000 pt down",
            PageSetup {
                origin_pt: PageOrigin {
                    x: 0.0,
                    y: 99_208.0,
                },
                ..custom_page(612.0, 792.0)
            },
        ),
    ];
    for (name, setup) in cases {
        assert_eq!(setup.validate(), Ok(()), "{name} must be accepted");
    }
}

#[test]
fn invalid_page_setups_are_refused_naming_the_field_and_code() -> TestResult {
    let cases = [
        (
            "a width of 71.99 pt",
            custom_page(71.99, 792.0),
            "size_pt.width",
        ),
        (
            "a width of 14400.01 pt",
            custom_page(14_400.01, 792.0),
            "size_pt.width",
        ),
        (
            "a width that is not a number",
            custom_page(f64::NAN, 792.0),
            "size_pt.width",
        ),
        (
            "an infinite width",
            custom_page(f64::INFINITY, 792.0),
            "size_pt.width",
        ),
        (
            "a height that is not a number",
            custom_page(612.0, f64::NAN),
            "size_pt.height",
        ),
        (
            "A4 at a width of 595.30 pt",
            PageSetup {
                preset: Preset::A4,
                ..custom_page(595.30, 841.8898)
            },
            "preset",
        ),
        (
            "A4 0.02 pt wider than the named size",
            PageSetup {
                preset: Preset::A4,
                ..custom_page(595.2956, 841.8898)
            },
            "preset",
        ),
        (
            "Letter at a height of 793 pt",
            PageSetup {
                preset: Preset::Letter,
                ..custom_page(612.0, 793.0)
            },
            "preset",
        ),
        (
            "a negative top margin",
            PageSetup {
                margins_pt: PageMargins {
                    top: -1.0,
                    ..NO_MARGINS
                },
                ..custom_page(612.0, 792.0)
            },
            "margins_pt.top",
        ),
        (
            "a top margin that is not a number",
            PageSetup {
                margins_pt: PageMargins {
                    top: f64::NAN,
                    ..NO_MARGINS
                },
                ..custom_page(612.0, 792.0)
            },
            "margins_pt.top",
        ),
        (
            "a right margin of -1 pt",
            PageSetup {
                margins_pt: PageMargins {
                    right: -1.0,
                    ..NO_MARGINS
                },
                ..custom_page(612.0, 792.0)
            },
            "margins_pt.right",
        ),
        (
            "a bottom margin that is not a number",
            PageSetup {
                margins_pt: PageMargins {
                    bottom: f64::NAN,
                    ..NO_MARGINS
                },
                ..custom_page(612.0, 792.0)
            },
            "margins_pt.bottom",
        ),
        (
            "a left margin that is not a number",
            PageSetup {
                margins_pt: PageMargins {
                    left: f64::NAN,
                    ..NO_MARGINS
                },
                ..custom_page(612.0, 792.0)
            },
            "margins_pt.left",
        ),
        (
            "left and right margins that fill the width",
            PageSetup {
                margins_pt: PageMargins {
                    left: 306.0,
                    right: 306.0,
                    ..NO_MARGINS
                },
                ..custom_page(612.0, 792.0)
            },
            "margins_pt",
        ),
        (
            "top and bottom margins that fill the height",
            PageSetup {
                margins_pt: PageMargins {
                    top: 396.0,
                    bottom: 396.0,
                    ..NO_MARGINS
                },
                ..custom_page(612.0, 792.0)
            },
            "margins_pt",
        ),
        (
            "no columns",
            PageSetup {
                columns: 0,
                ..custom_page(612.0, 792.0)
            },
            "columns",
        ),
        (
            "65 columns",
            PageSetup {
                columns: 65,
                ..custom_page(612.0, 792.0)
            },
            "columns",
        ),
        (
            "65 rows",
            PageSetup {
                rows: 65,
                ..custom_page(612.0, 792.0)
            },
            "rows",
        ),
        (
            "16 columns by 17 rows, which is 272 cells",
            PageSetup {
                columns: 16,
                rows: 17,
                ..custom_page(72.0, 72.0)
            },
            "rows",
        ),
        (
            "an origin x that is not a number",
            PageSetup {
                origin_pt: PageOrigin {
                    x: f64::NAN,
                    ..NO_ORIGIN
                },
                ..custom_page(612.0, 792.0)
            },
            "origin_pt.x",
        ),
        (
            "an origin x of -100000.01 pt",
            PageSetup {
                origin_pt: PageOrigin {
                    x: -100_000.01,
                    ..NO_ORIGIN
                },
                ..custom_page(612.0, 792.0)
            },
            "origin_pt.x",
        ),
        (
            "a grid whose right edge is at 100000.01 pt",
            PageSetup {
                origin_pt: PageOrigin {
                    x: 99_928.01,
                    ..NO_ORIGIN
                },
                ..custom_page(72.0, 72.0)
            },
            "origin_pt.x",
        ),
        (
            "a grid whose bottom edge is at 100001 pt",
            PageSetup {
                origin_pt: PageOrigin {
                    y: 99_209.0,
                    ..NO_ORIGIN
                },
                ..custom_page(612.0, 792.0)
            },
            "origin_pt.y",
        ),
        (
            "an origin y that is not a number",
            PageSetup {
                origin_pt: PageOrigin {
                    y: f64::NAN,
                    ..NO_ORIGIN
                },
                ..custom_page(612.0, 792.0)
            },
            "origin_pt.y",
        ),
    ];
    for (name, setup, field) in cases {
        let error = setup
            .validate()
            .err()
            .ok_or(format!("{name} must be refused"))?;
        assert_eq!(error.field(), field, "{name} names the wrong field");
        assert_eq!(
            error.code(),
            "page_setup_invalid",
            "{name} has the wrong code"
        );
        let prefix = format!("page_setup.{field} ");
        assert!(
            error.to_string().starts_with(prefix.as_str()),
            "{name} must be reported as {prefix}..., got: {error}"
        );
    }
    Ok(())
}

#[test]
fn orientation_is_landscape_only_when_the_width_exceeds_the_height() {
    let cases = [
        (
            "842 by 595 pt",
            custom_page(842.0, 595.0),
            Orientation::Landscape,
        ),
        (
            "595 by 842 pt",
            custom_page(595.0, 842.0),
            Orientation::Portrait,
        ),
        (
            "a 500 pt square",
            custom_page(500.0, 500.0),
            Orientation::Portrait,
        ),
        (
            "A4 turned on its side",
            PageSetup {
                preset: Preset::A4,
                ..custom_page(841.8898, 595.2756)
            },
            Orientation::Landscape,
        ),
    ];
    for (name, setup, expected) in cases {
        assert_eq!(setup.orientation(), expected, "{name}");
    }
}

#[test]
fn set_page_setup_is_one_undoable_edit() -> TestResult {
    let mut document = new_document()?;
    assert_eq!(
        document.page_setup(),
        None,
        "a new document has no page setup"
    );

    assert_eq!(
        document.apply(&[set_page_setup(Some(a4_portrait()))])?,
        Outcome::Changed
    );
    assert_eq!(
        document.page_setup().copied(),
        Some(a4_portrait()),
        "the command stores the setup"
    );
    assert_eq!(document.revision(), 1, "one transaction is one revision");
    assert_eq!(
        document.undo_depth(),
        1,
        "one transaction is one undo entry"
    );

    document.undo()?;
    assert_eq!(
        document.page_setup(),
        None,
        "undo removes the setup the edit added"
    );
    assert_eq!(document.revision(), 2, "undo is a new revision");

    document.redo()?;
    assert_eq!(
        document.page_setup().copied(),
        Some(a4_portrait()),
        "redo restores the setup"
    );
    Ok(())
}

#[test]
fn set_page_setup_replaces_and_removes_as_one_undoable_edit() -> TestResult {
    let mut document = new_document()?;
    document.apply(&[set_page_setup(Some(a4_portrait()))])?;

    document.apply(&[set_page_setup(Some(letter_portrait()))])?;
    assert_eq!(
        document.page_setup().copied(),
        Some(letter_portrait()),
        "a new setup replaces the old one"
    );
    assert_eq!(document.revision(), 2, "the replacement is one revision");

    document.apply(&[set_page_setup(None)])?;
    assert_eq!(document.page_setup(), None, "None removes the setup");
    assert_eq!(document.revision(), 3, "the removal is one revision");
    assert_eq!(document.undo_depth(), 3, "the removal is one undo entry");

    document.undo()?;
    assert_eq!(
        document.page_setup().copied(),
        Some(letter_portrait()),
        "undoing the removal restores the replaced setup"
    );
    document.undo()?;
    assert_eq!(
        document.page_setup().copied(),
        Some(a4_portrait()),
        "undoing the replacement restores the first setup"
    );
    Ok(())
}

#[test]
fn an_unchanged_page_setup_is_a_no_op() -> TestResult {
    let mut document = new_document()?;
    document.apply(&[set_page_setup(Some(a4_portrait()))])?;
    let before = document.clone();

    assert_eq!(
        document.apply(&[set_page_setup(Some(a4_portrait()))])?,
        Outcome::Unchanged,
        "the same setup again changes nothing"
    );
    assert_eq!(document.revision(), 1, "a no-op adds no revision");
    assert_eq!(document.undo_depth(), 1, "a no-op adds no undo entry");
    assert_eq!(
        document, before,
        "a no-op leaves the whole document as it was"
    );

    let mut empty = new_document()?;
    let empty_before = empty.clone();
    assert_eq!(
        empty.apply(&[set_page_setup(None)])?,
        Outcome::Unchanged,
        "removing a setup that is not there changes nothing"
    );
    assert_eq!(empty, empty_before);
    Ok(())
}

#[test]
fn an_invalid_page_setup_refuses_the_whole_transaction() -> TestResult {
    let mut document = new_document()?;
    let before = document.clone();
    let commands = [
        Command::Rename {
            title: "Renamed".to_owned(),
        },
        set_page_setup(Some(custom_page(50.0, 792.0))),
    ];

    let result = document
        .apply(&commands)
        .map_err(|error| (error.index, error.error.reason()));
    assert_eq!(
        result,
        Err((Some(1), Some("page_setup_invalid"))),
        "a 50 pt width is refused at command 1 with the page_setup_invalid reason"
    );
    assert_eq!(
        document, before,
        "the rename before it does not apply either"
    );
    assert_eq!(document.title(), "Page setup");
    assert_eq!(document.revision(), 0);
    assert_eq!(document.page_setup(), None);
    Ok(())
}

#[test]
fn page_setup_and_settings_change_independently() -> TestResult {
    let mut document = new_document()?;
    let settings = document.settings().clone();
    document.apply(&[set_page_setup(Some(a4_portrait()))])?;
    assert_eq!(
        document.settings(),
        &settings,
        "setting the page leaves the settings unchanged"
    );

    let setup = document.page_setup().copied();
    let edit = SettingsEdit {
        bond_length_pt: Some(40.0),
        ..SettingsEdit::default()
    };
    document.apply(&[Command::UpdateSettings(edit)])?;
    assert_ne!(
        document.settings(),
        &settings,
        "the settings edit took effect"
    );
    assert_eq!(
        document.page_setup().copied(),
        setup,
        "a settings edit leaves the page setup unchanged"
    );
    Ok(())
}

#[test]
fn copies_and_snapshots_keep_the_page_setup() -> TestResult {
    let mut document = new_document()?;
    document.apply(&[set_page_setup(Some(a4_portrait()))])?;

    let copy = document.copy_as(document_id("doc-page-setup-copy")?, "Copy")?;
    assert_eq!(
        copy.page_setup().copied(),
        Some(a4_portrait()),
        "a copy keeps the page setup"
    );

    let snapshot = document.without_history();
    assert_eq!(
        snapshot.page_setup().copied(),
        Some(a4_portrait()),
        "a snapshot keeps the page setup"
    );
    Ok(())
}

#[test]
fn restore_keeps_the_page_setup_and_its_history_replayable() -> TestResult {
    let mut document = new_document()?;
    document.apply(&[set_page_setup(Some(a4_portrait()))])?;
    document.apply(&[set_page_setup(Some(letter_portrait()))])?;
    document.undo()?;

    let mut restored = Document::restore(document.to_parts())?;
    assert_eq!(
        restored, document,
        "restoring the stored parts rebuilds the document"
    );
    assert_eq!(restored.page_setup().copied(), Some(a4_portrait()));

    restored.redo()?;
    assert_eq!(
        restored.page_setup().copied(),
        Some(letter_portrait()),
        "the restored redo entry replays the letter setup"
    );
    restored.undo()?;
    restored.undo()?;
    assert_eq!(
        restored.page_setup(),
        None,
        "the restored undo entries replay back to no setup"
    );
    restored.redo()?;
    restored.redo()?;
    assert_eq!(
        restored.page_setup().copied(),
        Some(letter_portrait()),
        "the restored redo entries replay forward to the letter setup"
    );
    Ok(())
}

#[test]
fn restore_refuses_a_stored_page_setup_that_is_invalid() -> TestResult {
    let mut parts = new_document()?.to_parts();
    parts.page_setup = Some(custom_page(50.0, 792.0));

    let error = Document::restore(parts)
        .err()
        .ok_or("restore must refuse a 50 pt page setup")?;
    assert!(
        error.to_string().contains("page_setup.size_pt.width"),
        "the refusal must name the field, got: {error}"
    );
    Ok(())
}

#[test]
fn restore_refuses_history_whose_page_setup_before_does_not_match_the_state() -> TestResult {
    let mut document = new_document()?;
    document.apply(&[set_page_setup(Some(a4_portrait()))])?;
    document.undo()?;

    let mut parts = document.to_parts();
    let undone = parts
        .redo
        .last_mut()
        .ok_or("the undone edit must be in the redo history")?;
    undone.page_setup = Some(Change {
        before: Some(letter_portrait()),
        after: Some(a4_portrait()),
    });

    let error = Document::restore(parts)
        .err()
        .ok_or("restore must refuse a redo entry whose before does not match the state")?;
    assert_eq!(
        error.to_string(),
        "redo history does not match the document",
        "the redo entry replays forward from the state, where its before is not present"
    );
    Ok(())
}
