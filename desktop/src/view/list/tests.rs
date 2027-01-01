//! The tests of `view/list.rs`.

use super::shares;

#[test]
fn name_and_folder_share_what_is_left() {
    assert_eq!(shares(600.0, 0.5), (300.0, 300.0));
    assert_eq!(shares(600.0, 0.25), (150.0, 450.0));
}

#[test]
fn neither_is_narrower_than_its_least_while_there_is_room() {
    assert_eq!(shares(600.0, 0.99), (460.0, 140.0));
    assert_eq!(shares(600.0, 0.0), (140.0, 460.0));
}

#[test]
fn without_room_they_halve_what_there_is() {
    assert_eq!(shares(200.0, 0.9), (100.0, 100.0));
    assert_eq!(shares(-30.0, 0.5), (0.0, 0.0));
}

#[test]
fn together_they_are_never_wider_than_what_is_left() {
    for rest in [0.0_f32, 90.0, 279.0, 280.0, 281.0, 700.0, 2000.0] {
        for share in [0.0_f32, 0.2, 0.5, 0.8, 1.0, 7.0, f32::NAN] {
            let (name, folder) = shares(rest, share);
            assert!((name + folder - rest).abs() < 0.01, "{rest} {share}");
            assert!(name >= 0.0 && folder >= 0.0, "{rest} {share}");
        }
    }
}
