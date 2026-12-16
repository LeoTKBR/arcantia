//! Regras de validação compartilhadas entre servidor (autoridade) e launcher (feedback na UI).
//!
//! O servidor **sempre** revalida: nunca confie no cliente.

use crate::math::Vec3;
use crate::messages::PlayerState;

pub const NICKNAME_MIN: usize = 3;
pub const NICKNAME_MAX: usize = 24;
pub const CHAT_MAX: usize = 256;

/// Velocidade máxima plausível (cm/s). Acima disso o estado é tratado como suspeito.
/// Valor provisório: o voo em vassoura/montaria é o mais rápido do jogo; calibrar em testes.
pub const MAX_PLAUSIBLE_SPEED: f32 = 6_000.0;

/// Limite absoluto de coordenadas aceitas (cm). O mapa do jogo cabe bem dentro disso.
pub const WORLD_BOUND: f32 = 2_000_000.0;

/// Valida um apelido. Permitidos: letras (inclusive acentuadas), dígitos, espaço, `_` e `-`.
pub fn nickname(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.len() != name.len() {
        return Err("não pode começar nem terminar com espaço".into());
    }
    let len = name.chars().count();
    if !(NICKNAME_MIN..=NICKNAME_MAX).contains(&len) {
        return Err(format!(
            "deve ter entre {NICKNAME_MIN} e {NICKNAME_MAX} caracteres"
        ));
    }
    if let Some(c) = name
        .chars()
        .find(|c| !(c.is_alphanumeric() || matches!(c, ' ' | '_' | '-')))
    {
        return Err(format!("caractere não permitido: {c:?}"));
    }
    Ok(())
}

/// Normaliza e valida uma mensagem de chat. Retorna o texto limpo.
pub fn chat(text: &str) -> Result<String, String> {
    let clean: String = text.trim().chars().filter(|c| !c.is_control()).collect();
    if clean.is_empty() {
        return Err("mensagem vazia".into());
    }
    if clean.chars().count() > CHAT_MAX {
        return Err(format!("mensagem excede {CHAT_MAX} caracteres"));
    }
    Ok(clean)
}

/// Verifica se um estado é numericamente válido e está dentro do mundo.
pub fn player_state(state: &PlayerState) -> Result<(), &'static str> {
    if !state.position.is_finite() || !state.rotation.is_finite() || !state.velocity.is_finite() {
        return Err("valores não finitos");
    }
    let p = state.position;
    if p.x.abs() > WORLD_BOUND || p.y.abs() > WORLD_BOUND || p.z.abs() > WORLD_BOUND {
        return Err("posição fora dos limites do mundo");
    }
    if state.velocity.distance(Vec3::ZERO) > MAX_PLAUSIBLE_SPEED {
        return Err("velocidade implausível");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nicknames() {
        assert!(nickname("Sebastian").is_ok());
        assert!(nickname("Poção-de_Wiggen 2").is_ok());
        assert!(nickname("ab").is_err());
        assert!(nickname(" Ominis").is_err());
        assert!(nickname("<script>").is_err());
        assert!(nickname(&"x".repeat(NICKNAME_MAX + 1)).is_err());
    }

    #[test]
    fn chat_strips_control_chars() {
        assert_eq!(chat("  olá\u{7}  ").unwrap(), "olá");
        assert!(chat("   ").is_err());
    }

    #[test]
    fn rejects_nan_state() {
        let mut s = PlayerState::default();
        assert!(player_state(&s).is_ok());
        s.position.x = f32::NAN;
        assert!(player_state(&s).is_err());
    }
}
