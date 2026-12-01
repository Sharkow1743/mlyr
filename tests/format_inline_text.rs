use std::time::Duration;

use mlyr::format::inline_text::{format_qiml_inline_text, parse_qiml_inline_text};

#[test]
fn test_parse_and_format_inline_synced_text() {
    let text = "Ne~ver ~gonna ~give ~you ~up";
    let footer = "0.3 0.6 0.9 1.2 1.5";
    let segs = parse_qiml_inline_text(text, Some(footer)).unwrap();

    assert_eq!(segs.len(), 6);
    assert_eq!(segs[0].offset, Duration::ZERO);
    assert_eq!(segs[0].text, "Ne");
    assert_eq!(segs[1].offset, Duration::from_millis(300));
    assert_eq!(segs[1].text, "ver ");
    assert_eq!(segs[2].offset, Duration::from_millis(600));
    assert_eq!(segs[2].text, "gonna ");
    assert_eq!(segs[3].offset, Duration::from_millis(900));
    assert_eq!(segs[3].text, "give ");
    assert_eq!(segs[4].offset, Duration::from_millis(1200));
    assert_eq!(segs[4].text, "you ");
    assert_eq!(segs[5].offset, Duration::from_millis(1500));
    assert_eq!(segs[5].text, "up");

    let (out_text, out_footer) = format_qiml_inline_text(&segs);
    assert_eq!(out_text, text);
    assert_eq!(out_footer.as_deref(), Some(footer));
}

#[test]
fn test_leading_tilde() {
    let text = "~Never ~gonna ~let ~you ~down";
    let footer = "0.2 0.5 0.8 1.1 1.4";
    let segs = parse_qiml_inline_text(text, Some(footer)).unwrap();

    assert_eq!(segs.len(), 5);
    assert_eq!(segs[0].offset, Duration::from_millis(200));
    assert_eq!(segs[0].text, "Never ");
    assert_eq!(segs[1].offset, Duration::from_millis(500));
    assert_eq!(segs[1].text, "gonna ");
}

#[test]
fn test_escaped_characters() {
    let text = "Rick\\~Astley ~Never ~gonna ~give";
    let footer = "0.5 1.0 1.5";
    let segs = parse_qiml_inline_text(text, Some(footer)).unwrap();

    assert_eq!(segs.len(), 4);
    assert_eq!(segs[0].text, "Rick~Astley ");
    assert_eq!(segs[1].text, "Never ");

    let (out_text, _) = format_qiml_inline_text(&segs);
    assert_eq!(out_text, text);
}
