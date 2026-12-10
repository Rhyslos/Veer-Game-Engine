use super::*;

#[test]
fn a_layer_name_game_code_cannot_use_or_taken_already_says_so() {
    let names: Vec<String> = ["Ground", "", "Fire ants", "Ground", "Enemies"]
        .iter()
        .map(|n| n.to_string())
        .collect();
    assert_eq!(layer_name_trouble(&names, 0), None);
    assert_eq!(layer_name_trouble(&names, 1), None);
    assert!(
        layer_name_trouble(&names, 2)
            .unwrap()
            .contains("can't use this name")
    );
    assert_eq!(
        layer_name_trouble(&names, 3).as_deref(),
        Some("Layer 1 is called Ground already, so Layer.Ground is that one.")
    );
    assert_eq!(layer_name_trouble(&names, 4), None);
    assert_eq!(layer_name_trouble(&names, 9), None);
}
