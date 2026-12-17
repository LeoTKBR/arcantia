//! Tenta vários endereços do mesmo servidor e fica com o primeiro que responder.

use std::net::SocketAddr;
use std::time::Duration;

use tokio::task::JoinSet;
use tokio::time::Instant;

use crate::{NetError, Result};

/// Vantagem de cada endereço sobre o seguinte.
const STAGGER: Duration = Duration::from_millis(300);
/// Com um certificado diferente do esperado em mãos, quanto ainda esperar os outros endereços.
const MISMATCH_GRACE: Duration = Duration::from_millis(1500);

/// Executa `connect` em cada endereço, na ordem, começando o próximo quando o anterior falha ou
/// demora. As tentativas que sobram são canceladas. Se todas falharem, o erro é o mais útil:
/// certificado trocado primeiro, senão o do endereço preferido.
pub(crate) async fn first<T, F, Fut>(targets: Vec<SocketAddr>, connect: F) -> Result<T>
where
    F: Fn(SocketAddr) -> Fut,
    Fut: Future<Output = Result<T>> + Send + 'static,
    T: Send + 'static,
{
    let mut waiting = targets.into_iter().enumerate();
    let mut running = JoinSet::new();
    let mut failure: Option<(usize, NetError)> = None;
    let mut give_up: Option<Instant> = None;
    loop {
        let more = match waiting.next() {
            Some((order, addr)) => {
                let attempt = connect(addr);
                running.spawn(async move { (order, attempt.await) });
                true
            }
            None => false,
        };
        // Espera um resultado; com endereços na fila, só até a vez do próximo.
        loop {
            let deadline = if more {
                Some(Instant::now() + STAGGER)
            } else {
                give_up
            };
            let finished = match deadline {
                Some(t) => match tokio::time::timeout_at(t, running.join_next()).await {
                    Ok(r) => r,
                    Err(_) if more => break,
                    Err(_) => None,
                },
                None => running.join_next().await,
            };
            match finished {
                Some(Ok((_, Ok(value)))) => return Ok(value),
                Some(Ok((order, Err(e)))) => {
                    let mismatch = matches!(e, NetError::FingerprintMismatch(_));
                    if mismatch {
                        give_up = Some(Instant::now() + MISMATCH_GRACE);
                    }
                    let better = match &failure {
                        None => true,
                        Some((_, NetError::FingerprintMismatch(_))) => false,
                        Some((known, _)) => mismatch || order < *known,
                    };
                    if better {
                        failure = Some((order, e));
                    }
                    if more {
                        break;
                    }
                }
                Some(Err(_)) if more => break,
                Some(Err(_)) => {}
                None => {
                    return Err(failure.map_or(NetError::Timeout, |(_, e)| e));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FingerprintMismatch;

    fn targets(n: u16) -> Vec<SocketAddr> {
        (1..=n).map(|p| ([127, 0, 0, 1], p).into()).collect()
    }

    async fn wait(ms: u64) {
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }

    #[tokio::test]
    async fn slow_or_broken_targets_do_not_block_the_good_one() {
        let started = Instant::now();
        let got = first(targets(3), |a| async move {
            match a.port() {
                1 => wait(60_000).await,
                2 => return Err(NetError::StreamClosed),
                _ => {}
            }
            Ok(a.port())
        })
        .await;
        assert_eq!(got.unwrap(), 3);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn the_first_address_wins_when_it_is_fast() {
        let got = first(targets(2), |a| async move { Ok(a.port()) }).await;
        assert_eq!(got.unwrap(), 1);
    }

    #[tokio::test]
    async fn reports_the_most_useful_error() {
        let all_fail = first(targets(2), |a| async move {
            match a.port() {
                1 => Err::<(), _>(NetError::StreamClosed),
                _ => Err(NetError::Timeout),
            }
        })
        .await;
        assert!(matches!(all_fail, Err(NetError::StreamClosed)));

        // Certificado trocado aparece mesmo com outro endereço pendurado.
        let mismatch = first(targets(2), |a| async move {
            if a.port() == 1 {
                wait(60_000).await;
            }
            Err::<(), _>(NetError::FingerprintMismatch(FingerprintMismatch {
                expected: "a".into(),
                actual: "b".into(),
            }))
        })
        .await;
        assert!(matches!(mismatch, Err(NetError::FingerprintMismatch(_))));
        assert!(first(Vec::new(), |_| async { Ok(()) }).await.is_err());
    }
}
