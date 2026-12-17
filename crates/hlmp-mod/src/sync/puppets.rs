//! Registro dos bonecos (puppets) que representam jogadores e entidades no jogo (#9, #13, #25).
//!
//! Lógica pura, usada pela ponte com a engine: sabe **o que deveria existir** (desejado),
//! **o que existe** (ator criado, um ponteiro opaco `u64`) e **o que falta criar**, respeitando
//! um orçamento de criações por segundo (spawn é caro e roda na game thread).
//!
//! Regras de vida (#13):
//! - saída/despawn → o ator é devolvido para ser destruído;
//! - desconexão → todos são devolvidos para destruição;
//! - troca de mapa → os ponteiros viram lixo: são **esquecidos sem destruir** (o mapa novo
//!   já os destruiu) e recriados quando o jogador voltar ao mundo.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Orçamento de criações: no máximo `burst` de uma vez, repondo `per_second`.
#[derive(Debug, Clone)]
pub struct SpawnBudget {
    tokens: f32,
    burst: f32,
    per_second: f32,
    last: Option<Instant>,
}

impl SpawnBudget {
    pub fn new(burst: u32, per_second: f32) -> Self {
        Self {
            tokens: burst as f32,
            burst: burst as f32,
            per_second: per_second.max(0.0),
            last: None,
        }
    }

    /// Tenta gastar uma criação em `now`.
    pub fn take(&mut self, now: Instant) -> bool {
        if let Some(last) = self.last {
            let dt = now.saturating_duration_since(last).as_secs_f32();
            self.tokens = (self.tokens + dt * self.per_second).min(self.burst);
        }
        self.last = Some(now);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// Estado de um boneco.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot<D> {
    /// Dados para criar/atualizar o boneco (visual, classe...).
    pub desired: D,
    /// Ator no jogo, se criado.
    pub actor: Option<u64>,
    /// Criação pedida e ainda sem resposta.
    pub spawning: bool,
    /// Os dados mudaram depois da criação (ex.: visual novo): reaplicar.
    pub dirty: bool,
    /// Falhas seguidas de criação (para desistir de classes inexistentes).
    pub failures: u32,
    /// Não tentar de novo antes deste instante.
    pub retry_at: Option<Instant>,
}

/// Depois de tantas falhas seguidas, o boneco não é mais tentado (até mudar de dados).
pub const MAX_FAILURES: u32 = 3;
/// Espera depois de uma falha de criação.
pub const RETRY_DELAY: Duration = Duration::from_secs(5);

/// Bonecos indexados por `K` (id do jogador ou da entidade).
#[derive(Debug, Clone)]
pub struct PuppetRegistry<K: Ord + Copy, D: Clone + PartialEq> {
    slots: BTreeMap<K, Slot<D>>,
}

impl<K: Ord + Copy, D: Clone + PartialEq> Default for PuppetRegistry<K, D> {
    fn default() -> Self {
        Self {
            slots: BTreeMap::new(),
        }
    }
}

impl<K: Ord + Copy, D: Clone + PartialEq> PuppetRegistry<K, D> {
    /// Quer (ou atualiza) o boneco `key`.
    pub fn want(&mut self, key: K, desired: D) {
        match self.slots.get_mut(&key) {
            Some(slot) => {
                if slot.desired != desired {
                    slot.desired = desired;
                    slot.dirty = slot.actor.is_some();
                    slot.failures = 0;
                    slot.retry_at = None;
                }
            }
            None => {
                self.slots.insert(
                    key,
                    Slot {
                        desired,
                        actor: None,
                        spawning: false,
                        dirty: false,
                        failures: 0,
                        retry_at: None,
                    },
                );
            }
        }
    }

    /// Não quer mais o boneco: devolve o ator a destruir (se existir).
    pub fn forget(&mut self, key: K) -> Option<u64> {
        self.slots.remove(&key).and_then(|s| s.actor)
    }

    /// Desconexão: esquece todos e devolve os atores a destruir.
    pub fn forget_all(&mut self) -> Vec<u64> {
        let actors = self.slots.values().filter_map(|s| s.actor).collect();
        self.slots.clear();
        actors
    }

    /// Troca de mapa: os atores deixaram de existir; mantém o desejado para recriar. As
    /// falhas são zeradas (no mapa novo a classe pode estar carregada).
    pub fn world_unloaded(&mut self) {
        for slot in self.slots.values_mut() {
            slot.actor = None;
            slot.spawning = false;
            slot.dirty = false;
            slot.failures = 0;
            slot.retry_at = None;
        }
    }

    pub fn get(&self, key: K) -> Option<&Slot<D>> {
        self.slots.get(&key)
    }

    pub fn actor(&self, key: K) -> Option<u64> {
        self.slots.get(&key).and_then(|s| s.actor)
    }

    /// Qual chave tem este ator (para traduzir o alvo de um feitiço).
    pub fn key_of(&self, actor: u64) -> Option<K> {
        self.slots
            .iter()
            .find(|(_, s)| s.actor == Some(actor))
            .map(|(k, _)| *k)
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn actors(&self) -> impl Iterator<Item = (K, u64)> + '_ {
        self.slots
            .iter()
            .filter_map(|(k, s)| s.actor.map(|a| (*k, a)))
    }

    /// `true` se o boneco precisa ser criado agora e há orçamento; marca como "criando".
    pub fn begin_spawn(&mut self, key: K, now: Instant, budget: &mut SpawnBudget) -> bool {
        let Some(slot) = self.slots.get_mut(&key) else {
            return false;
        };
        if slot.actor.is_some()
            || slot.spawning
            || slot.failures >= MAX_FAILURES
            || slot.retry_at.is_some_and(|t| now < t)
        {
            return false;
        }
        if !budget.take(now) {
            return false;
        }
        slot.spawning = true;
        true
    }

    /// Resultado de uma criação. Devolve o ator a destruir se o boneco deixou de ser
    /// desejado enquanto era criado (ex.: o jogador saiu nesse meio tempo).
    pub fn spawn_finished(&mut self, key: K, actor: Option<u64>, now: Instant) -> Option<u64> {
        let Some(slot) = self.slots.get_mut(&key) else {
            return actor;
        };
        if !slot.spawning {
            // Criação de antes de uma troca de mapa: o ator já não vale.
            return None;
        }
        slot.spawning = false;
        match actor {
            Some(a) => {
                slot.actor = Some(a);
                slot.failures = 0;
                slot.retry_at = None;
            }
            None => {
                slot.failures += 1;
                slot.retry_at = Some(now + RETRY_DELAY);
            }
        }
        None
    }

    /// O ator ficou inválido (destruído pelo jogo): recriar depois.
    pub fn actor_lost(&mut self, key: K) {
        if let Some(slot) = self.slots.get_mut(&key) {
            slot.actor = None;
            slot.dirty = false;
        }
    }

    /// A criação nem chegou a ser tentada (sem acesso à game thread): volta a "pendente" sem
    /// contar como falha.
    pub fn cancel_spawn(&mut self, key: K) {
        if let Some(slot) = self.slots.get_mut(&key) {
            slot.spawning = false;
        }
    }

    /// Pega e limpa a marca de "dados mudaram".
    pub fn take_dirty(&mut self, key: K) -> bool {
        self.slots
            .get_mut(&key)
            .map(|s| std::mem::take(&mut s.dirty))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_limits_and_refills() {
        let t0 = Instant::now();
        let mut b = SpawnBudget::new(2, 1.0);
        assert!(b.take(t0));
        assert!(b.take(t0));
        assert!(!b.take(t0));
        assert!(b.take(t0 + Duration::from_secs(1)));
        assert!(!b.take(t0 + Duration::from_secs(1)));
    }

    #[test]
    fn lifecycle_join_spawn_leave() {
        let t0 = Instant::now();
        let mut budget = SpawnBudget::new(10, 10.0);
        let mut r: PuppetRegistry<u32, &str> = PuppetRegistry::default();
        r.want(1, "visual-a");
        assert!(r.begin_spawn(1, t0, &mut budget));
        assert!(!r.begin_spawn(1, t0, &mut budget), "já criando");
        assert_eq!(r.spawn_finished(1, Some(0xAA), t0), None);
        assert_eq!(r.actor(1), Some(0xAA));
        assert_eq!(r.key_of(0xAA), Some(1));
        r.want(1, "visual-b");
        assert!(r.take_dirty(1));
        assert!(!r.take_dirty(1));
        assert_eq!(r.forget(1), Some(0xAA));
        assert!(r.is_empty());
    }

    #[test]
    fn leaving_while_spawning_destroys_the_late_actor() {
        let t0 = Instant::now();
        let mut budget = SpawnBudget::new(10, 10.0);
        let mut r: PuppetRegistry<u32, ()> = PuppetRegistry::default();
        r.want(1, ());
        assert!(r.begin_spawn(1, t0, &mut budget));
        assert_eq!(r.forget(1), None);
        assert_eq!(r.spawn_finished(1, Some(0xBB), t0), Some(0xBB));
    }

    #[test]
    fn map_change_forgets_without_destroying_and_respawns() {
        let t0 = Instant::now();
        let mut budget = SpawnBudget::new(10, 10.0);
        let mut r: PuppetRegistry<u32, ()> = PuppetRegistry::default();
        r.want(1, ());
        r.want(2, ());
        for k in [1, 2] {
            assert!(r.begin_spawn(k, t0, &mut budget));
            r.spawn_finished(k, Some(u64::from(k) * 16), t0);
        }
        r.world_unloaded();
        assert_eq!(r.actors().count(), 0);
        assert_eq!(r.len(), 2, "continua desejado");
        assert!(r.begin_spawn(1, t0, &mut budget));
        // Uma criação pedida antes da troca de mapa e respondida depois é ignorada.
        r.want(3, ());
        assert!(r.begin_spawn(3, t0, &mut budget));
        r.world_unloaded();
        assert_eq!(r.spawn_finished(3, Some(0xCC), t0), None);
        assert_eq!(r.actor(3), None);
    }

    #[test]
    fn disconnect_returns_everything() {
        let t0 = Instant::now();
        let mut budget = SpawnBudget::new(10, 10.0);
        let mut r: PuppetRegistry<u32, ()> = PuppetRegistry::default();
        r.want(1, ());
        r.want(2, ());
        r.begin_spawn(1, t0, &mut budget);
        r.spawn_finished(1, Some(7), t0);
        assert_eq!(r.forget_all(), vec![7]);
        assert!(r.is_empty());
    }

    #[test]
    fn failures_back_off_and_give_up() {
        let t0 = Instant::now();
        let mut budget = SpawnBudget::new(100, 100.0);
        let mut r: PuppetRegistry<u32, &str> = PuppetRegistry::default();
        r.want(1, "classe-inexistente");
        let mut now = t0;
        for _ in 0..MAX_FAILURES {
            assert!(r.begin_spawn(1, now, &mut budget));
            r.spawn_finished(1, None, now);
            assert!(
                !r.begin_spawn(1, now, &mut budget),
                "espera antes de tentar"
            );
            now += RETRY_DELAY;
        }
        assert!(!r.begin_spawn(1, now, &mut budget), "desistiu");
        r.want(1, "outra-classe");
        assert!(
            r.begin_spawn(1, now, &mut budget),
            "dados novos: tenta de novo"
        );
    }

    #[test]
    fn cancelled_spawn_is_retried_without_failure() {
        let now = Instant::now();
        let mut budget = SpawnBudget::new(10, 10.0);
        let mut reg: PuppetRegistry<u32, u8> = PuppetRegistry::default();
        reg.want(1, 0);
        assert!(reg.begin_spawn(1, now, &mut budget));
        assert!(!reg.begin_spawn(1, now, &mut budget), "já está criando");
        reg.cancel_spawn(1);
        assert_eq!(reg.get(1).map(|s| s.failures), Some(0));
        assert!(reg.begin_spawn(1, now, &mut budget));

        // Desistiu depois de MAX_FAILURES; um mapa novo dá outra chance.
        let mut t = now;
        reg.spawn_finished(1, None, t);
        for _ in 1..MAX_FAILURES {
            t += RETRY_DELAY;
            assert!(reg.begin_spawn(1, t, &mut budget));
            reg.spawn_finished(1, None, t);
        }
        t += RETRY_DELAY;
        assert!(!reg.begin_spawn(1, t, &mut budget), "desistiu");
        reg.world_unloaded();
        assert!(reg.begin_spawn(1, t, &mut budget));
    }
}
