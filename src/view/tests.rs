use super::readable_on;

#[test]
fn numbers_are_dark_on_light_colors_and_white_on_dark_ones() {
    assert_eq!(readable_on("#fdd835"), "#212121");
    assert_eq!(readable_on("#8e24aa"), "#ffffff");
}
