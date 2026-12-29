//! The 54 characters in words: families, looks, and what to expect of each.
use super::game::{CharacterInfo, LookChoice};
use super::look;
use super::spec::ROWS;

/// In the order to show them.
const FAMILIES: [(&str, &[usize]); 8] = [
    ("Mario and friends", &[0, 1, 7, 8, 4, 5, 6, 2, 3, 39]),
    ("Rivals", &[10, 11, 9, 19, 14, 37, 38, 17]),
    ("Toads", &[13, 29, 30, 31, 32, 15, 28]),
    ("Koopas", &[12, 42, 43, 20, 27, 52, 53, 48, 49, 50, 51]),
    ("Magikoopas", &[33, 34, 35, 36]),
    ("Shy Guys", &[16, 44, 45, 46, 47]),
    ("Piantas and Nokis", &[21, 22, 23, 24, 25, 26]),
    ("Goombas and Monty Mole", &[40, 41, 18]),
];
fn notes(id: usize) -> Vec<String> {
    let row = &ROWS[id];
    let mut n: Vec<&str> = vec![];
    if look::has_look(id) && !look::is_shell(id) {
        n.push(match id {
            2 => "Wears the design on his tie, and team colors on his boxing glove.",
            6 => "Wears team colors on saddle, spikes and shoes. The rest shares its pictures with his skin.",
            9 => "Wears the design on his belly, and team colors on shell and bands.",
            19 => "Wears the design on his bandana, and team colors on his shell.",
            38 => "Wears the design on his stem, and team colors on his flower.",
            14 | 37 => "Mild: a headband and tongue in team colors. Bold: the design covers the whole ghost.",
            21..=23 => "Wears team colors on skirt and leaves. The skirt is one small picture, used all around.",
            24..=26 => "Wears the design on the shell robe. One picture is used for front and back.",
            _ => "Wears the cap of the design, and the front of the shirt on the stem.",
        });
    } else if row.front == "mirror" || row.front == "shared" {
        n.push("The game draws one half of the shirt and mirrors it. The half on the player's left is used, so letters and one-sided pictures come out mirrored on the other side.");
    }
    if look::is_shell(id) {
        n.push("The shell is one plate, used again and again, so it takes team colors and a star instead of your picture.");
    }
    if row.front == "clean" && id != 28 {
        n.push("Front and back are drawn in full, so letters are readable.");
    }
    let mut n: Vec<String> = n.into_iter().map(String::from).collect();
    if let Some([_, part]) = &row.own {
        n.push(format!(
            "Keeps the original color of the {part}, so that the color variants stay different."
        ));
    }
    n
}
pub fn all() -> Vec<CharacterInfo> {
    FAMILIES
        .iter()
        .flat_map(|(family, ids)| ids.iter().map(move |&id| (family, id)))
        .map(|(family, id)| CharacterInfo {
            id,
            name: ROWS[id].name.clone(),
            family: family.to_string(),
            notes: notes(id),
            looks: if look::has_bold(id) {
                [("mild", "Mild"), ("bold", "Bold")]
                    .map(|(id, label)| LookChoice {
                        id: id.into(),
                        label: label.into(),
                    })
                    .into()
            } else {
                vec![]
            },
            own_part: ROWS[id].own.as_ref().map(|o| o[1].clone()),
        })
        .collect()
}
