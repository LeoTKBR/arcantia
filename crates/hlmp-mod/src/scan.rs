//! Busca de padrões de bytes ("assinaturas") — lógica pura, testável em qualquer SO.
//!
//! Formato do padrão: bytes em hex separados por espaço; `?` ou `??` é curinga.
//! Ex.: `"48 8B 05 ?? ?? ?? ?? 48 8B 0C C8"`.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern(Vec<Option<u8>>);

#[derive(Debug, thiserror::Error)]
#[error("padrão inválido: token {0:?}")]
pub struct PatternError(String);

impl Pattern {
    pub fn parse(text: &str) -> Result<Self, PatternError> {
        let bytes = text
            .split_whitespace()
            .map(|tok| match tok {
                "?" | "??" => Ok(None),
                hex => u8::from_str_radix(hex, 16)
                    .map(Some)
                    .map_err(|_| PatternError(hex.into())),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if bytes.is_empty() || bytes[0].is_none() {
            return Err(PatternError(text.into()));
        }
        Ok(Self(bytes))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Posição da primeira ocorrência em `haystack`.
    pub fn find(&self, haystack: &[u8]) -> Option<usize> {
        self.positions(haystack).next()
    }

    /// Até `limit` ocorrências (para conferir se a assinatura é única, #1).
    pub fn find_all(&self, haystack: &[u8], limit: usize) -> Vec<usize> {
        self.positions(haystack).take(limit).collect()
    }

    fn positions<'a>(&'a self, haystack: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
        // `parse` garante que o primeiro byte não é curinga.
        let first = self.0.first().copied().flatten();
        let n = self.0.len();
        let end = if first.is_some() && haystack.len() >= n {
            haystack.len() - n + 1
        } else {
            0
        };
        (0..end).filter(move |&i| {
            Some(haystack[i]) == first
                && self
                    .0
                    .iter()
                    .zip(&haystack[i..i + n])
                    .all(|(p, b)| p.is_none_or(|p| p == *b))
        })
    }
}

/// Alvo de uma instrução com deslocamento relativo ao RIP:
/// `endereço_da_instrução + tamanho_da_instrução + deslocamento`.
pub fn rip_target(instruction: usize, instruction_len: usize, displacement: i32) -> usize {
    (instruction + instruction_len).wrapping_add_signed(displacement as isize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_with_wildcards() {
        let p = Pattern::parse("48 8B 05 ?? ?? ?? ?? 48").unwrap();
        let hay = [0x90, 0x48, 0x8B, 0x05, 1, 2, 3, 4, 0x48, 0xC3];
        assert_eq!(p.find(&hay), Some(1));
        assert_eq!(Pattern::parse("48 8B 06").unwrap().find(&hay), None);
    }

    #[test]
    fn finds_all_occurrences() {
        let p = Pattern::parse("AA ?? CC").unwrap();
        let hay = [0xAA, 0x01, 0xCC, 0xAA, 0x02, 0xCC, 0xAA];
        assert_eq!(p.find_all(&hay, 10), vec![0, 3]);
        assert_eq!(p.find_all(&hay, 1), vec![0]);
        assert!(p.find_all(&[0xAA], 10).is_empty());
    }

    #[test]
    fn rejects_bad_patterns() {
        assert!(Pattern::parse("").is_err());
        assert!(Pattern::parse("?? 48").is_err());
        assert!(Pattern::parse("ZZ").is_err());
    }

    #[test]
    fn rip_relative() {
        assert_eq!(rip_target(0x1000, 7, 0x20), 0x1027);
        assert_eq!(rip_target(0x1000, 7, -0x10), 0x0FF7);
    }
}
