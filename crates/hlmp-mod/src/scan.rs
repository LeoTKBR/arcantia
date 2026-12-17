//! Busca de padrões de bytes ("assinaturas") — lógica pura, testável em qualquer SO.
//!
//! Formato do padrão: bytes em hex separados por espaço; `?` ou `??` é curinga.
//! Ex.: `"48 8B 05 ?? ?? ?? ?? 48 8B 0C C8"`.
//!
//! Também ficam aqui as partes puras que a varredura usa: a tabela de seções do PE
//! ([`parse_sections`]), a escolha do alvo quando um padrão casa várias vezes ([`Targets`]) e
//! a descoberta do índice do `ProcessEvent` na vtable ([`find_vtable_index`]).

/// Bytes comparados de uma vez em [`Pattern::find_all`].
const BLOCK: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    bytes: Vec<Option<u8>>,
    /// Os dois bytes fixos mais raros (posição, valor): filtram quase tudo antes da comparação
    /// completa. Com um único byte fixo, os dois são iguais.
    anchors: [(usize, u8); 2],
}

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
        let mut fixed: Vec<(usize, u8)> = bytes
            .iter()
            .enumerate()
            .filter_map(|(i, b)| b.map(|b| (i, b)))
            .collect();
        fixed.sort_by_key(|&(i, b)| (commonness(b), i));
        let anchors = match (bytes.first(), fixed.as_slice()) {
            (Some(Some(_)), [only]) => [*only, *only],
            (Some(Some(_)), [a, b, ..]) => [*a, *b],
            _ => return Err(PatternError(text.into())),
        };
        Ok(Self { bytes, anchors })
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Posição da primeira ocorrência em `haystack`.
    pub fn find(&self, haystack: &[u8]) -> Option<usize> {
        self.find_all(haystack, 1).first().copied()
    }

    /// Até `limit` ocorrências, em ordem.
    ///
    /// O executável tem ~110 MB de código: compara [`BLOCK`] posições por vez só nos dois bytes
    /// mais raros (laço que o compilador vetoriza) e confere o padrão inteiro nos candidatos.
    pub fn find_all(&self, haystack: &[u8], limit: usize) -> Vec<usize> {
        let mut found = Vec::new();
        if haystack.len() < self.len() || limit == 0 {
            return found;
        }
        let starts = haystack.len() - self.len() + 1;
        let [(offset_a, a), (offset_b, b)] = self.anchors;
        let (blocks_a, _) = haystack[offset_a..offset_a + starts].as_chunks::<BLOCK>();
        let (blocks_b, _) = haystack[offset_b..offset_b + starts].as_chunks::<BLOCK>();
        for (n, (block_a, block_b)) in blocks_a.iter().zip(blocks_b).enumerate() {
            let any = block_a.iter().zip(block_b).fold(0u8, |acc, (x, y)| {
                acc | (u8::from(*x == a) & u8::from(*y == b))
            });
            if any == 0 {
                continue;
            }
            for i in n * BLOCK..(n + 1) * BLOCK {
                if self.matches_at(haystack, i) {
                    found.push(i);
                    if found.len() == limit {
                        return found;
                    }
                }
            }
        }
        let tail = blocks_a.len() * BLOCK..starts;
        found.extend(
            tail.filter(|&i| self.matches_at(haystack, i))
                .take(limit - found.len()),
        );
        found
    }

    fn matches_at(&self, haystack: &[u8], start: usize) -> bool {
        self.anchors.iter().all(|&(o, b)| haystack[start + o] == b)
            && self
                .bytes
                .iter()
                .zip(&haystack[start..])
                .all(|(p, b)| p.is_none_or(|p| p == *b))
    }
}

/// Quão comum é um byte em código x64 (0 = raro). Só orienta a escolha das âncoras.
fn commonness(byte: u8) -> u8 {
    match byte {
        0x00 => 4,
        0x48 | 0x8B | 0xFF | 0xCC => 3,
        0x01 | 0x0F | 0x24 | 0x41 | 0x44 | 0x4C | 0x89 | 0x8D | 0xE8 => 2,
        0x05 | 0x08 | 0x0D | 0x10 | 0x20 | 0x28 | 0x30 | 0x40 | 0x49 | 0x74 | 0x75 | 0x83
        | 0x85 | 0xC0 | 0xC3 | 0xC7 => 1,
        _ => 0,
    }
}

/// Alvo de uma instrução com deslocamento relativo ao RIP:
/// `endereço_da_instrução + tamanho_da_instrução + deslocamento`.
pub fn rip_target(instruction: usize, instruction_len: usize, displacement: i32) -> usize {
    instruction
        .wrapping_add(instruction_len)
        .wrapping_add_signed(displacement as isize)
}

// ---------------------------------------------------------------------------
// Escolha do alvo
// ---------------------------------------------------------------------------

/// Alvos distintos resolvidos pelas ocorrências de uma assinatura, com a contagem de cada um.
///
/// O mesmo global costuma ser usado em milhares de lugares: várias ocorrências são normais,
/// desde que todas apontem para o **mesmo** alvo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Targets(Vec<(usize, usize)>);

impl Targets {
    pub fn add(&mut self, target: usize) {
        self.add_many(target, 1);
    }

    fn add_many(&mut self, target: usize, hits: usize) {
        match self.0.iter_mut().find(|(t, _)| *t == target) {
            Some((_, n)) => *n += hits,
            None => self.0.push((target, hits)),
        }
    }

    /// Total de ocorrências.
    pub fn hits(&self) -> usize {
        self.0.iter().map(|(_, n)| n).sum()
    }

    /// Quantos alvos diferentes apareceram (o ideal é 1).
    pub fn distinct(&self) -> usize {
        self.0.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().map(|(t, _)| *t)
    }

    /// O alvo, se todas as ocorrências concordam.
    pub fn unique(&self) -> Option<usize> {
        match self.0.as_slice() {
            [(target, _)] => Some(*target),
            _ => None,
        }
    }

    /// Alvo com mais ocorrências, se não houver empate.
    pub fn most_voted(&self) -> Option<usize> {
        let &(target, best) = self.0.iter().max_by_key(|(_, n)| *n)?;
        (self.0.iter().filter(|(_, n)| *n == best).count() == 1).then_some(target)
    }

    /// Soma as ocorrências de outra assinatura da mesma estrutura.
    pub fn merge(&mut self, other: &Self) {
        for &(target, hits) in &other.0 {
            self.add_many(target, hits);
        }
    }
}

/// Índice da vtable cuja entrada é um dos `targets`. `preferred` (o índice configurado) vence
/// se também casar; com mais de um índice possível, não escolhe nenhum.
pub fn find_vtable_index(vtable: &[usize], targets: &Targets, preferred: usize) -> Option<usize> {
    let is_target = |entry: &usize| targets.iter().any(|t| t == *entry);
    if vtable.get(preferred).is_some_and(is_target) {
        return Some(preferred);
    }
    let mut matching = (0..vtable.len()).filter(|&i| is_target(&vtable[i]));
    let index = matching.next()?;
    matching.next().is_none().then_some(index)
}

// ---------------------------------------------------------------------------
// Seções do PE
// ---------------------------------------------------------------------------

/// `IMAGE_SCN_MEM_EXECUTE` e `IMAGE_SCN_MEM_WRITE`.
const SCN_EXECUTE: u32 = 0x2000_0000;
const SCN_WRITE: u32 = 0x8000_0000;

/// Uma seção do executável (endereço relativo à base da imagem).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    pub rva: usize,
    pub size: usize,
    pub characteristics: u32,
}

impl Section {
    /// Código de verdade: executável e **não** gravável. Os nomes das seções do jogo são
    /// embaralhados e há uma região gravável e executável de 274 MB que não interessa; só as
    /// flags do cabeçalho valem.
    pub fn is_code(&self) -> bool {
        self.characteristics & SCN_EXECUTE != 0 && self.characteristics & SCN_WRITE == 0
    }
}

/// Tabela de seções a partir dos cabeçalhos DOS/PE (`headers` = início da imagem mapeada).
pub fn parse_sections(headers: &[u8]) -> Option<Vec<Section>> {
    const SECTION_HEADER_SIZE: usize = 40;

    let u16_at = |at: usize| -> Option<usize> {
        let bytes = headers.get(at..at.checked_add(2)?)?;
        Some(u16::from_le_bytes(bytes.try_into().ok()?).into())
    };
    let u32_at = |at: usize| -> Option<u32> {
        let bytes = headers.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    let nt = u32_at(0x3C)? as usize;
    if headers.get(..2)? != b"MZ" || headers.get(nt..nt.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    // IMAGE_NT_HEADERS: Signature (4) + IMAGE_FILE_HEADER (20) + OptionalHeader.
    let count = u16_at(nt + 6)?;
    let table = nt + 24 + u16_at(nt + 20)?;
    (0..count)
        .map(|i| {
            let entry = table + i * SECTION_HEADER_SIZE;
            let (virtual_size, raw_size) = (u32_at(entry + 8)?, u32_at(entry + 16)?);
            Some(Section {
                rva: u32_at(entry + 12)? as usize,
                size: if virtual_size != 0 {
                    virtual_size
                } else {
                    raw_size
                } as usize,
                characteristics: u32_at(entry + 36)?,
            })
        })
        .collect()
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
        assert!(p.find_all(&hay, 0).is_empty());
        assert!(p.find_all(&[0xAA], 10).is_empty());
    }

    /// A busca em blocos precisa dar o mesmo resultado da comparação posição a posição,
    /// inclusive nas bordas dos blocos, com sobreposição e no fim do buffer.
    #[test]
    fn block_search_matches_naive_search() {
        // Poucos valores distintos: muitos candidatos falsos e verdadeiros.
        let mut seed = 1u32;
        let hay: Vec<u8> = (0..1_000)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                [0x48, 0x8B, 0x05][(seed >> 16) as usize % 3]
            })
            .collect();
        for text in ["48", "48 8B", "48 ?? 05", "05 05 ?? ?? 8B", "8B ?? ??"] {
            let p = Pattern::parse(text).unwrap();
            for len in [1, 63, 64, 65, 66, 127, 128, 129, 1_000] {
                let hay = &hay[..len];
                let naive: Vec<usize> = (0..(len + 1).saturating_sub(p.len()))
                    .filter(|&i| {
                        p.bytes
                            .iter()
                            .zip(&hay[i..])
                            .all(|(p, b)| p.is_none_or(|p| p == *b))
                    })
                    .collect();
                assert_eq!(p.find_all(hay, usize::MAX), naive, "{text} em {len} bytes");
                assert_eq!(p.find_all(hay, 2), naive[..naive.len().min(2)]);
            }
        }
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

    #[test]
    fn many_hits_on_one_target_are_not_ambiguous() {
        let mut t = Targets::default();
        assert_eq!((t.unique(), t.most_voted()), (None, None));
        (0..1_360).for_each(|_| t.add(0x97E_B7E0));
        assert_eq!((t.hits(), t.distinct()), (1_360, 1));
        assert_eq!(t.unique(), Some(0x97E_B7E0));

        t.add(0x1000);
        assert_eq!(t.unique(), None);
        assert_eq!(t.most_voted(), Some(0x97E_B7E0));

        let mut tie = Targets::default();
        tie.add(1);
        tie.add(2);
        assert_eq!(tie.most_voted(), None, "empate não escolhe");
        let mut other = Targets::default();
        other.add(2);
        tie.merge(&other);
        assert_eq!(tie.most_voted(), Some(2));
    }

    #[test]
    fn vtable_index_prefers_configured_and_rejects_ambiguity() {
        let mut targets = Targets::default();
        targets.add(0xA0);
        targets.add(0xB0);
        assert_eq!(find_vtable_index(&[1, 2, 0xA0], &targets, 0), Some(2));
        assert_eq!(find_vtable_index(&[0xB0, 2, 0xA0], &targets, 2), Some(2));
        assert_eq!(find_vtable_index(&[0xB0, 2, 0xA0], &targets, 1), None);
        assert_eq!(find_vtable_index(&[1, 2, 3], &targets, 99), None);
    }

    /// Cabeçalho PE mínimo com as seções `(tamanho virtual, rva, tamanho no arquivo, flags)`.
    fn pe_headers(sections: &[(u32, u32, u32, u32)]) -> Vec<u8> {
        const NT: usize = 0x80;
        const OPTIONAL: usize = 0xF0;
        let mut h = vec![0u8; NT + 24 + OPTIONAL + sections.len() * 40];
        h[..2].copy_from_slice(b"MZ");
        h[0x3C] = NT as u8;
        h[NT..NT + 4].copy_from_slice(b"PE\0\0");
        h[NT + 6] = sections.len() as u8;
        h[NT + 20] = OPTIONAL as u8;
        for (i, (vsize, rva, raw, flags)) in sections.iter().enumerate() {
            let at = NT + 24 + OPTIONAL + i * 40;
            for (offset, value) in [(8, vsize), (12, rva), (16, raw), (36, flags)] {
                h[at + offset..at + offset + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        h
    }

    #[test]
    fn only_executable_read_only_sections_are_code() {
        let h = pe_headers(&[
            (0x6A0_0000, 0x1000, 0x6A0_0000, 0x6000_0020), // código (RX)
            (0x100, 0x700_0000, 0x200, 0x4000_0040),       // dados (R)
            (0x1120_0000, 0x900_0000, 0x10, 0xE000_0060),  // proteção (RWX)
            (0, 0x1A40_0000, 0x3000, 0x6000_0020),         // sem VirtualSize
        ]);
        let sections = parse_sections(&h).unwrap();
        assert_eq!(sections.len(), 4);
        let code: Vec<_> = sections
            .iter()
            .filter(|s| s.is_code())
            .map(|s| (s.rva, s.size))
            .collect();
        assert_eq!(code, vec![(0x1000, 0x6A0_0000), (0x1A40_0000, 0x3000)]);
    }

    #[test]
    fn truncated_or_foreign_headers_are_rejected() {
        let h = pe_headers(&[(1, 2, 3, 4)]);
        assert!(parse_sections(&h[..h.len() - 1]).is_none());
        assert!(parse_sections(&[]).is_none());
        assert!(parse_sections(&[0; 0x400]).is_none());
        let mut bad = h;
        bad[0x3C..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse_sections(&bad).is_none());
    }
}
