use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;

use super::write;

#[test]
fn plain_text_and_both_tsv_types_share_one_pasteboard_item() {
    let board = NSPasteboard::pasteboardWithUniqueName();
    let text = "café\t温度\r\n";
    write(&board, text).unwrap();
    let items = board.pasteboardItems().unwrap();
    assert_eq!(items.count(), 1);
    let item = items.objectAtIndex(0);
    for kind in [
        "public.utf8-plain-text",
        "public.tab-separated-values-text",
        "public.utf8-tab-separated-values-text",
    ] {
        assert_eq!(
            item.stringForType(&NSString::from_str(kind))
                .unwrap_or_else(|| panic!("missing {kind}"))
                .to_string(),
            text
        );
    }
    board.clearContents();
}

#[test]
fn copying_identical_contents_advances_the_change_count() {
    let board = NSPasteboard::pasteboardWithUniqueName();
    write(&board, "same").unwrap();
    let pending = board.changeCount();
    assert_eq!(pending, board.changeCount());
    write(&board, "same").unwrap();
    assert_ne!(pending, board.changeCount());
    board.clearContents();
}
