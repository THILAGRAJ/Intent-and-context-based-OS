use crate::http::sse_frame;
use crate::hub::valid_kind;
use crate::json::esc;

#[test]
fn sse_frame_splits_lines() {
    assert_eq!(
        sse_frame("input", "a\nb"),
        "event: input\ndata: a\ndata: b\n\n"
    );
}

#[test]
fn json_escapes_quotes_and_controls() {
    assert_eq!(esc("say \"hi\"\n\u{1}"), "\"say \\\"hi\\\"\\n\\u0001\"");
}

#[test]
fn only_known_device_kinds() {
    assert!(valid_kind("tv"));
    assert!(!valid_kind("toaster"));
    assert!(!valid_kind("tv\n"));
}
