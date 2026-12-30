use super::*;

#[test]
fn render_board_svg_reports_rule_breaks_as_errors() {
    let out = render_board_svg(default_board_config(), false).unwrap();
    // Default: a home of 4, L = 17, G = 10, N = 6.
    assert_eq!((out.width, out.height), (622.0, 122.0));

    let mut c = default_board_config();
    c.track_length = 1_000_000;
    let Err(ParchisteError::Build(message)) = render_board_svg(c, false) else {
        panic!("an oversized board should be rejected");
    };
    assert!(message.contains("trackLength is 1000000"), "{message}");
}
