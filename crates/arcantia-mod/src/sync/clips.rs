//! Escolha das animações de uma criatura pelo nome.
//!
//! Cada espécie tem as próprias animações (`SPD_BM_Walk_Loop_Fwd_anm`, `Trl_Cmbt_Idle_01_anm`). O
//! jogo as carrega junto com a classe; a ponte lista as que servem no esqueleto do boneco e aqui
//! escolhemos uma para parado, andando, correndo e atacando. Assim qualquer criatura que o dono
//! do servidor usar ganha movimento, sem tabela por espécie.

use super::anim::Clip;

/// O que as criaturas usam (ver `anim::entity_motion`).
const WANTED: [Clip; 4] = [Clip::Idle, Clip::Walk, Clip::Jog, Clip::Cast];

/// Trechos de transição, reações e poses: nunca servem de animação principal.
const NEVER: [&str; 24] = [
    "start", "end", "turn", "add", "rct", "finisher", "death", "pose", "break", "spawn", "land",
    "stop", "air", "jump", "burrow", "teleport", "egg", "retreat", "ch", "face", "stealth", "swim",
    "fly", "ref",
];
/// De lado e de costas: não servem para andar.
const SIDEWAYS: [&str; 8] = ["lft", "rht", "left", "right", "bwd", "45", "90", "135"];

/// Nota do nome para a animação (maior = melhor). `None` = não serve.
fn score(name: &str, clip: Clip) -> Option<i32> {
    let lower = name.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split('_')
        .filter(|w| !w.is_empty() && *w != "anm")
        .collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let starts = |list: &[&str]| {
        words
            .iter()
            .any(|w| list.iter().any(|prefix| w.starts_with(prefix)))
    };
    if has(&NEVER) {
        return None;
    }
    let mut points = -(words.len() as i32);
    match clip {
        Clip::Idle => {
            if !has(&["idle"]) {
                return None;
            }
            points += 3 * i32::from(has(&["bm"]));
        }
        Clip::Walk | Clip::Jog => {
            let gait = match clip {
                Clip::Walk => starts(&["walk"]),
                _ => starts(&["run", "jog", "sprint", "gallop", "trot"]),
            };
            if !gait || has(&SIDEWAYS) || has(&["atk", "attack"]) {
                return None;
            }
            points += 4 * i32::from(has(&["loop"]));
            points += 3 * i32::from(has(&["fwd"]));
            points += 2 * i32::from(has(&["bm"]));
            points -= 2 * i32::from(starts(&["walkslow", "walkmed"]));
        }
        Clip::Cast => {
            if !has(&["atk", "attack", "bite", "swipe"])
                || starts(&["run", "dash", "loop", "wall", "taunt", "charge"])
            {
                return None;
            }
        }
        Clip::Sprint | Clip::Fall | Clip::Swim => return None,
    }
    Some(points)
}

/// Melhor animação para cada movimento, como posição em `names`.
pub fn choose(names: &[String]) -> Vec<(Clip, usize)> {
    WANTED
        .into_iter()
        .filter_map(|clip| {
            names
                .iter()
                .enumerate()
                .filter_map(|(i, name)| Some((score(name, clip)?, i)))
                // Empate: o nome que vem antes, para todos verem a mesma animação.
                .max_by(|a, b| a.0.cmp(&b.0).then_with(|| names[b.1].cmp(&names[a.1])))
                .map(|(_, i)| (clip, i))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(names: &[&str]) -> Vec<(Clip, String)> {
        let names: Vec<String> = names.iter().map(|s| (*s).to_owned()).collect();
        choose(&names)
            .into_iter()
            .map(|(c, i)| (c, names[i].clone()))
            .collect()
    }

    #[test]
    fn picks_the_main_animations_of_a_spider() {
        let chosen = pick(&[
            "SPD_Cmbt_Idle_Turn_Lft_45_anm",
            "SPD_Idle_Stance_B_anm",
            "SPD_BM_Idle_anm",
            "SPD_Rct_Death_Idle_Pose_anm",
            "SPD_BM_WalkSlow_Loop_Fwd_anm",
            "SPD_BM_Walk_Loop_Fwd_anm",
            "SPD_BM_Walk_Loop_Bwd_anm",
            "SPD_BM_Run_Loop_Lft_135_anm",
            "SPD_BM_Run_Loop_Fwd_anm",
            "SPD_Cmbt_Atk_Run_Start_anm",
            "SPD_Cmbt_Atk_Burrow_Strike_anm",
            "SPD_Cmbt_Atk_Spit_anm",
        ]);
        assert_eq!(
            chosen,
            [
                (Clip::Idle, "SPD_BM_Idle_anm".to_owned()),
                (Clip::Walk, "SPD_BM_Walk_Loop_Fwd_anm".to_owned()),
                (Clip::Jog, "SPD_BM_Run_Loop_Fwd_anm".to_owned()),
                (Clip::Cast, "SPD_Cmbt_Atk_Spit_anm".to_owned()),
            ]
        );
    }

    #[test]
    fn nothing_useful_means_nothing_chosen() {
        assert!(
            pick(&[
                "SPD_Rct_PopUp_Bwd_01_anm",
                "Trl_Cmbt_LF_Idle_Turn_Rht_90_anm"
            ])
            .is_empty()
        );
    }
}
