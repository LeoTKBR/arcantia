//! Como os jogadores chegam até este servidor.
//!
//! Uma tarefa acompanha a rede enquanto o servidor está ligado: escolhe a placa certa (`local`),
//! tenta abrir as portas no roteador (`igd`: UPnP; `pmp`: NAT-PMP/PCP), descobre o IP público e se
//! há outro NAT no caminho (`public`) e testa o endereço que será divulgado. Repete de tempos em
//! tempos: renova o que abriu e percebe o roteador que reiniciou, o IP que mudou, o UPnP que foi
//! ligado depois e o redirecionamento feito à mão.
//!
//! Nada aqui impede o servidor de subir. Quando não dá para abrir sozinho, [`Reachability::steps`]
//! diz exatamente o que fazer.

mod igd;
mod local;
mod pmp;
mod public;

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use arcantia_net::CertVerification;
use arcantia_protocol::accounts::{AccountAction, accounts_port};
use arcantia_protocol::{HostPort, ServerAddress};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};

pub use local::{VpnAddress, is_public};

/// Com tudo certo: renova (o prazo pedido ao roteador é de 1 h) e recria o que ele esqueceu.
const RENEW: Duration = Duration::from_secs(10 * 60);
/// Sem conseguir: tenta de novo, cada vez mais espaçado.
const RETRY: [Duration; 4] = [
    Duration::from_secs(30),
    Duration::from_secs(60),
    Duration::from_secs(120),
    Duration::from_secs(300),
];
/// Teto da abertura de portas (um roteador travado não pode prender a tarefa).
const MAPPING_TIMEOUT: Duration = Duration::from_secs(25);
const SELF_TEST_TIMEOUT: Duration = Duration::from_secs(4);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
/// Por quanto tempo a entrada de alguém de fora prova que as portas estão abertas.
const CONTACT_VALID_SECS: u64 = 6 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Proto {
    Udp,
    Tcp,
}

impl fmt::Display for Proto {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Udp => "UDP",
            Self::Tcp => "TCP",
        })
    }
}

/// Redirecionamento de uma porta no roteador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Forward {
    proto: Proto,
    internal: u16,
    external: u16,
}

impl Forward {
    const fn new(proto: Proto, port: u16) -> Self {
        Self {
            proto,
            internal: port,
            external: port,
        }
    }
}

/// Última vez que alguém da internet completou uma conexão. É a única prova definitiva de que as
/// portas estão abertas: nem todo roteador deixa testar o endereço público de dentro da rede.
#[derive(Debug, Default)]
pub struct OutsideContact {
    game: AtomicU64,
    accounts: AtomicU64,
}

impl OutsideContact {
    pub(crate) fn note(&self, proto: Proto, peer: IpAddr) {
        // 25.x (Hamachi) e 26.x (Radmin) são redes de VPN usando faixas públicas.
        let vpn =
            matches!(peer.to_canonical(), IpAddr::V4(ip) if matches!(ip.octets()[0], 25 | 26));
        if is_public(peer.to_canonical()) && !vpn {
            let at = match proto {
                Proto::Udp => &self.game,
                Proto::Tcp => &self.accounts,
            };
            at.store(crate::now_unix(), Ordering::Relaxed);
        }
    }

    fn recent(&self, now: u64) -> bool {
        [&self.game, &self.accounts]
            .iter()
            .all(|at| at.load(Ordering::Relaxed) + CONTACT_VALID_SECS > now)
    }
}

/// Portas em que o servidor escuta.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ports {
    /// UDP do jogo.
    pub game: u16,
    /// TCP das contas para quem vem de fora. Normalmente a mesma do jogo, em que o portal também
    /// atende: basta redirecionar uma porta.
    pub accounts: u16,
}

impl Ports {
    fn forwards(self) -> [Forward; 2] {
        [
            Forward::new(Proto::Udp, self.game),
            Forward::new(Proto::Tcp, self.accounts),
        ]
    }
}

impl fmt::Display for Ports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.accounts == self.game {
            write!(f, "a porta {} (TCP e UDP)", self.game)
        } else {
            write!(f, "as portas UDP {} e TCP {}", self.game, self.accounts)
        }
    }
}

/// Situação para quem vem da internet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Outlook {
    /// Primeira verificação em andamento.
    #[default]
    Checking,
    /// Comprovado: o endereço divulgado respondeu ao teste ou alguém de fora já entrou.
    Open,
    /// Deve funcionar (portas abertas no roteador ou IP público na própria máquina), sem prova.
    Likely,
    /// Só falta redirecionar as portas no roteador.
    NeedsPorts,
    /// Há outro roteador entre o nosso e a internet (dois roteadores ou CGNAT).
    BehindNat,
    /// O endereço de `public_address` não respondeu ao teste.
    AnnouncedSilent,
    /// Sem informação suficiente.
    Unknown,
}

/// De onde dá para usar um endereço.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Internet,
    /// `public_address`: quem sabe de onde funciona é o dono.
    Announced,
    /// Só quem está na mesma VPN.
    Vpn(&'static str),
    /// Só quem está na mesma rede (casa).
    Lan,
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Internet => f.write_str("pela internet"),
            Self::Announced => f.write_str("informado em public_address"),
            Self::Vpn(name) => write!(f, "só para quem está na sua rede do {name}"),
            Self::Lan => f.write_str("só para quem está na mesma rede que você"),
        }
    }
}

/// Retrato da rede num instante.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reachability {
    pub outlook: Outlook,
    /// Verificação em andamento (o resto é da anterior).
    pub busy: bool,
    pub ports: Ports,
    pub lan: Option<IpAddr>,
    pub gateway: Option<Ipv4Addr>,
    pub ipv6: Option<Ipv6Addr>,
    pub vpns: Vec<VpnAddress>,
    pub public: Option<IpAddr>,
    /// `public_address` do `server.toml`.
    pub announced: Option<String>,
    /// Abertura automática ligada (`upnp` no `server.toml`).
    pub automatic: bool,
    /// Como as portas foram abertas: `"UPnP"`, `"NAT-PMP"` ou `"PCP"`.
    pub method: Option<&'static str>,
    /// Portas de fora, quando foi o roteador que as deu (podem ser outras).
    pub external: Option<Ports>,
    /// Por que não abriu sozinho.
    pub error: Option<String>,
    /// Aparelho com UPnP que não é o roteador da internet.
    pub other_router: Option<IpAddr>,
    /// A internet desta máquina sai por uma VPN.
    pub through_vpn: bool,
}

impl Reachability {
    /// Endereço para os jogadores e de onde ele funciona.
    pub fn share(&self) -> Option<(String, Scope)> {
        if let Some(a) = &self.announced {
            return Some((a.clone(), Scope::Announced));
        }
        if let Some(ip) = self.public.filter(|_| self.outlook != Outlook::BehindNat) {
            let ports = self.external.unwrap_or(self.ports);
            return Some((address(ip, ports), Scope::Internet));
        }
        if let Some(v) = self.vpns.first() {
            return Some((address(v.ip.into(), self.ports), Scope::Vpn(v.name)));
        }
        Some((address(self.lan?, self.ports), Scope::Lan))
    }

    /// Outros endereços que também servem: (para quem, endereço).
    pub fn alternatives(&self) -> Vec<(String, String)> {
        let main = self.share().map(|(a, _)| a);
        let lan = self.lan.map(|ip| ("Na mesma rede".to_owned(), ip));
        let vpns = self
            .vpns
            .iter()
            .map(|v| (format!("Pelo {}", v.name), IpAddr::V4(v.ip)));
        let ipv6 = self.ipv6.map(|ip| {
            let who = "Por IPv6 (se o roteador deixar entrar)".to_owned();
            (who, IpAddr::V6(ip))
        });
        lan.into_iter()
            .chain(vpns)
            .chain(ipv6)
            .map(|(who, ip)| (who, address(ip, self.ports)))
            .filter(|(_, a)| Some(a) != main.as_ref())
            .collect()
    }

    /// Situação em uma frase.
    pub fn headline(&self) -> String {
        let how = match (self.method, self.external) {
            (Some(m), Some(e)) => format!(": {m} abriu {e} no roteador"),
            _ => String::new(),
        };
        match self.outlook {
            Outlook::Checking => "Verificando a rede...".into(),
            Outlook::Open if self.announced.is_some() => {
                "Aberto: o endereço informado foi testado e responde".into()
            }
            Outlook::Open => format!("Aberto para a internet, testado{how}"),
            Outlook::Likely if self.method.is_some() => {
                format!("Deve estar aberto para a internet{how}")
            }
            Outlook::Likely => "Esta máquina tem IP público próprio".into(),
            Outlook::NeedsPorts => format!(
                "Falta redirecionar {} no roteador para receber jogadores da internet",
                self.ports
            ),
            Outlook::BehindNat => {
                "Há outro roteador (ou a rede da operadora) entre o seu e a internet".into()
            }
            Outlook::AnnouncedSilent => {
                "O endereço informado em public_address não respondeu ao teste".into()
            }
            Outlook::Unknown => "Não foi possível descobrir o IP público".into(),
        }
    }

    /// O que o dono deve fazer, em ordem. Vazio = nada.
    pub fn steps(&self) -> Vec<String> {
        if matches!(self.outlook, Outlook::Checking | Outlook::Open) {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Some(e) = &self.error {
            out.push(format!("Abertura automática: {e}."));
        } else if !self.automatic && self.outlook != Outlook::Likely {
            out.push("A abertura automática está desligada (upnp = false).".into());
        }
        if let Some(ip) = self.other_router {
            out.push(format!(
                "O aparelho {ip} oferece UPnP, mas não é ele que leva à internet; foi ignorado."
            ));
        }
        if self.through_vpn {
            out.push(
                "A internet desta máquina está saindo por uma VPN: desligue-a ou exclua o servidor \
                 dela."
                    .into(),
            );
        }
        let ports = self.ports;
        let lan = self
            .lan
            .map_or("o IP desta máquina".to_owned(), |ip| ip.to_string());
        match self.outlook {
            Outlook::Checking | Outlook::Open => {}
            Outlook::Likely => out.push(format!(
                "Muitos roteadores não deixam testar de dentro da rede: peça a alguém de fora para \
                 entrar. Se não conseguir, libere {ports} no firewall desta máquina (no Windows, \
                 liberar-firewall.bat) ou do provedor, se for um servidor alugado."
            )),
            Outlook::AnnouncedSilent => out.push(format!(
                "Confira se o túnel ou redirecionamento está ligado e leva {ports} para {lan}. \
                 Alguns roteadores não deixam testar de dentro da rede: confirme com alguém de fora."
            )),
            Outlook::NeedsPorts | Outlook::Unknown => {
                match self.gateway {
                    Some(g) => out.push(format!("Abra a página do roteador: http://{g}")),
                    None => out.push("Abra a página do roteador.".into()),
                }
                out.push(
                    "O mais fácil é ligar o UPnP lá: o servidor percebe sozinho em alguns minutos."
                        .into(),
                );
                out.push(format!(
                    "Ou crie um redirecionamento (port forwarding, servidor virtual ou NAT): {ports}, \
                     igual por fora e por dentro, para {lan}. Reserve esse IP para esta máquina no \
                     DHCP, para a regra não se perder."
                ));
                out.push(
                    "Já redirecionou? Há roteadores que não deixam testar de dentro da rede: peça a \
                     alguém de fora para entrar. Quando entrar, este aviso some."
                        .into(),
                );
                out.push(WITHOUT_ROUTER.into());
            }
            Outlook::BehindNat => {
                out.push(format!(
                    "Se são dois aparelhos seus (modem da operadora e roteador): ponha o modem em \
                     modo bridge, ou redirecione {ports} nos dois, um apontando para o outro."
                ));
                out.push(
                    "Se a operadora usa CGNAT (um IP para vários clientes): peça um IP público. \
                     Nenhuma configuração do seu roteador resolve."
                        .into(),
                );
                out.push(WITHOUT_ROUTER.into());
            }
        }
        out
    }
}

const WITHOUT_ROUTER: &str = "Sem mexer no roteador: use com seus amigos uma VPN de jogos \
    (Tailscale, ZeroTier, Radmin VPN; o endereço dela aparece aqui sozinho) ou um túnel que aceite \
    TCP e UDP, informando o endereço dele em public_address (no painel: Configurações, \
    Endereço público).";

/// Endereço para digitar no launcher. A porta de contas só aparece quando ele não a acharia
/// sozinho.
fn address(ip: IpAddr, ports: Ports) -> String {
    let host_port = |port| HostPort {
        host: ip.to_string(),
        port,
    };
    let explicit = ports.accounts != ports.game && ports.accounts != accounts_port(ports.game);
    ServerAddress {
        game: host_port(ports.game),
        accounts: explicit.then(|| host_port(ports.accounts)),
    }
    .to_string()
}

/// O que a tarefa precisa saber.
#[derive(Debug, Clone)]
pub struct Settings {
    pub bind: IpAddr,
    pub ports: Ports,
    /// O servidor também escuta em IPv6.
    pub ipv6: bool,
    /// Abrir portas no roteador.
    pub automatic: bool,
    /// Perguntar o IP público a servidores STUN.
    pub discover_public: bool,
    pub announced: Option<String>,
    /// Certificado do servidor, para o teste do endereço.
    pub fingerprint: String,
    pub contact: Arc<OutsideContact>,
}

/// Tarefa de rede em execução.
#[derive(Debug)]
pub struct ReachHandle {
    state: watch::Receiver<Reachability>,
    again: Arc<Notify>,
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl ReachHandle {
    pub fn current(&self) -> Reachability {
        self.state.borrow().clone()
    }

    /// Verifica de novo agora.
    pub fn check_now(&self) {
        self.again.notify_one();
    }

    /// Espera a primeira verificação terminar (no máximo `timeout`).
    pub async fn ready(&self, timeout: Duration) {
        let mut state = self.state.clone();
        let done = state.wait_for(|r| r.outlook != Outlook::Checking);
        let _ = tokio::time::timeout(timeout, done).await;
    }

    /// Fecha as portas que abriu no roteador e encerra.
    pub async fn shutdown(mut self) {
        let _ = self.stop.send(true);
        let limit = CLOSE_TIMEOUT + Duration::from_secs(1);
        if tokio::time::timeout(limit, &mut self.task).await.is_err() {
            self.task.abort();
        }
    }
}

pub fn spawn(settings: Settings) -> ReachHandle {
    let initial = Reachability {
        busy: true,
        ports: settings.ports,
        announced: settings.announced.clone(),
        automatic: settings.automatic,
        ..Reachability::default()
    };
    let (state_tx, state) = watch::channel(initial);
    let (stop, stop_rx) = watch::channel(false);
    let again = Arc::new(Notify::new());
    let task = tokio::spawn(run(settings, state_tx, again.clone(), stop_rx));
    ReachHandle {
        state,
        again,
        stop,
        task,
    }
}

/// Portas abertas, por qualquer dos protocolos.
#[derive(Debug)]
enum Mapping {
    Igd(igd::Igd),
    Pmp(pmp::Pmp),
}

impl Mapping {
    fn method(&self) -> &'static str {
        match self {
            Self::Igd(_) => "UPnP",
            Self::Pmp(p) => p.name(),
        }
    }

    fn external(&self) -> Option<Ports> {
        let forwards: Vec<Forward> = match self {
            Self::Igd(m) => m.forwards().collect(),
            Self::Pmp(m) => m.forwards().collect(),
        };
        let port = |proto| {
            let found = forwards.iter().find(|f| f.proto == proto)?;
            Some(found.external)
        };
        Some(Ports {
            game: port(Proto::Udp)?,
            accounts: port(Proto::Tcp)?,
        })
    }

    async fn external_ip(&self) -> Option<IpAddr> {
        match self {
            Self::Igd(m) => m.external_ip().await,
            Self::Pmp(m) => m.external_ip().await,
        }
    }

    async fn renew(&mut self) -> Result<(), String> {
        match self {
            Self::Igd(m) => m.renew().await,
            Self::Pmp(m) => m.renew().await,
        }
    }

    async fn close(&self) {
        let closing = async {
            match self {
                Self::Igd(m) => m.close().await,
                Self::Pmp(m) => m.close().await,
            }
        };
        match tokio::time::timeout(CLOSE_TIMEOUT, closing).await {
            Ok(()) => info!("{}: portas fechadas no roteador", self.method()),
            Err(_) => debug!("o roteador não respondeu ao fechar as portas"),
        }
    }
}

/// Portas abertas e para qual IP desta máquina.
type Opened = Option<(Ipv4Addr, Mapping)>;

async fn run(
    settings: Settings,
    state: watch::Sender<Reachability>,
    again: Arc<Notify>,
    mut stop: watch::Receiver<bool>,
) {
    // Servidor só desta máquina (testes): não há rede para acompanhar.
    if settings.bind.is_loopback() {
        state.send_modify(|r| {
            r.busy = false;
            r.lan = Some(settings.bind);
            r.outlook = Outlook::Unknown;
        });
        let _ = stop.changed().await;
        return;
    }
    let mut opened: Opened = None;
    let mut failures = 0;
    loop {
        state.send_modify(|r| r.busy = true);
        let found = tokio::select! {
            found = check(&settings, &mut opened) => found,
            _ = stop.changed() => break,
        };
        failures = match found.outlook {
            Outlook::Open | Outlook::Likely => 0,
            _ => failures + 1,
        };
        report(&state.borrow(), &found);
        state.send_replace(found);
        let wait = match failures {
            0 => RENEW,
            n => RETRY[RETRY.len().min(n) - 1],
        };
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = again.notified() => {}
            _ = stop.changed() => break,
        }
    }
    if let Some((_, mapping)) = opened {
        mapping.close().await;
    }
}

/// Registra no log quando a situação muda.
fn report(old: &Reachability, new: &Reachability) {
    if old.outlook == new.outlook && old.share() == new.share() && old.error == new.error {
        return;
    }
    let endereco = new.share().map(|(a, _)| a).unwrap_or_default();
    if matches!(new.outlook, Outlook::Open | Outlook::Likely) {
        info!(%endereco, "rede: {}", new.headline());
    } else {
        warn!(%endereco, "rede: {}", new.headline());
        for step in new.steps() {
            warn!("rede: {step}");
        }
    }
}

/// Uma verificação completa.
async fn check(settings: &Settings, opened: &mut Opened) -> Reachability {
    let net = local::discover(settings.bind).await;
    let mut r = Reachability {
        outlook: Outlook::Unknown,
        ports: settings.ports,
        lan: net.lan.map(IpAddr::V4),
        gateway: net.gateway,
        ipv6: net.ipv6.filter(|_| settings.ipv6),
        vpns: net.vpns,
        announced: settings.announced.clone(),
        automatic: settings.automatic,
        through_vpn: net.through_vpn,
        ..Reachability::default()
    };
    let Some(lan) = net.lan else {
        r.error = Some("esta máquina está sem rede".into());
        return r;
    };

    // Servidor alugado ou modem em bridge ligado direto ao computador.
    let direct = is_public(lan.into());
    let mut router_ip = None;
    if direct {
        r.public = Some(lan.into());
    } else {
        let stun = if settings.discover_public {
            public::public_ip(lan).await.map(IpAddr::V4)
        } else {
            None
        };
        if settings.automatic {
            let opening = open_ports(&mut r, lan, stun, opened);
            if tokio::time::timeout(MAPPING_TIMEOUT, opening)
                .await
                .is_err()
            {
                r.error = Some("o roteador demorou demais para responder".into());
            }
        }
        if let Some((_, mapping)) = opened {
            r.method = Some(mapping.method());
            r.external = mapping.external();
            let asking = tokio::time::timeout(CLOSE_TIMEOUT, mapping.external_ip());
            router_ip = asking.await.ok().flatten();
        }
        // O que o roteador diz ter vale mais: é nele que as portas foram abertas.
        r.public = router_ip.filter(|&ip| is_public(ip)).or(stun);
    }

    // Serve para qualquer arranjo: redirecionamento manual, dois roteadores, túnel. Com o IP
    // público na própria máquina não provaria nada (o teste nem sairia dela).
    let mut proven = settings.contact.recent(crate::now_unix());
    if !proven
        && (!direct || r.announced.is_some())
        && let Some((address, Scope::Internet | Scope::Announced)) = r.share()
    {
        proven = self_test(&address, &settings.fingerprint).await;
    }
    r.outlook = if proven {
        Outlook::Open
    } else if r.announced.is_some() {
        Outlook::AnnouncedSilent
    } else if router_ip.is_some_and(|ip| !is_public(ip)) {
        Outlook::BehindNat
    } else if direct || (r.method.is_some() && r.public.is_some()) {
        Outlook::Likely
    } else if let Some(ip) = r.public {
        match public::behind_another_router(ip).await {
            Some(true) => Outlook::BehindNat,
            _ => Outlook::NeedsPorts,
        }
    } else {
        Outlook::Unknown
    };
    r
}

/// Renova o que já está aberto ou tenta abrir; preenche `error` e `other_router`.
async fn open_ports(
    r: &mut Reachability,
    lan: Ipv4Addr,
    public: Option<IpAddr>,
    opened: &mut Opened,
) {
    if let Some((opened_for, mapping)) = opened {
        let renewed = if *opened_for == lan {
            mapping.renew().await
        } else {
            Err("o IP desta máquina mudou".into())
        };
        let Err(e) = renewed else { return };
        info!("refazendo a abertura de portas: {e}");
        mapping.close().await;
        *opened = None;
    }
    let wanted = r.ports.forwards();
    let targets = igd::ssdp_targets(r.gateway);
    let search = igd::search(lan, r.gateway, public, targets).await;
    r.other_router = search.other;
    let mut refused = match search.open(lan, &wanted).await {
        Some(Ok(m)) => {
            *opened = Some((lan, Mapping::Igd(m)));
            return;
        }
        Some(Err(e)) => Some(e),
        None => None,
    };
    if let Some(gateway) = r.gateway {
        match pmp::open(gateway, lan, &wanted).await {
            Some(Ok(m)) => {
                *opened = Some((lan, Mapping::Pmp(m)));
                return;
            }
            Some(Err(e)) => refused = refused.or(Some(e)),
            None => {}
        }
    }
    r.error = Some(refused.unwrap_or_else(|| match r.gateway {
        Some(g) => format!(
            "o roteador ({g}) não respondeu a UPnP, NAT-PMP nem PCP; costuma ser UPnP desligado nele"
        ),
        None => "nenhum roteador com UPnP encontrado".into(),
    }));
}

/// O endereço divulgado leva mesmo a este servidor, no jogo e nas contas? Feito de dentro da rede:
/// passar é prova; falhar, não.
async fn self_test(address: &str, fingerprint: &str) -> bool {
    let pinned = || CertVerification::Pinned(fingerprint.to_owned());
    let both = async {
        tokio::join!(
            arcantia_net::query_status(address, pinned()),
            arcantia_net::accounts::request(address, pinned(), AccountAction::Status)
        )
    };
    match tokio::time::timeout(SELF_TEST_TIMEOUT, both).await {
        Ok((Ok(_), Ok(_))) => true,
        Ok((game, accounts)) => {
            debug!(address, jogo = ?game.err(), contas = ?accounts.err(), "teste do endereço falhou");
            false
        }
        Err(_) => {
            debug!(address, "teste do endereço sem resposta");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAME: Ports = Ports {
        game: 7777,
        accounts: 7777,
    };

    fn at_home(outlook: Outlook) -> Reachability {
        Reachability {
            outlook,
            ports: SAME,
            lan: Some([192, 168, 0, 5].into()),
            gateway: Some([192, 168, 0, 1].into()),
            public: Some([179, 104, 1, 2].into()),
            automatic: true,
            ..Reachability::default()
        }
    }

    #[test]
    fn shares_the_address_that_reaches_farthest() {
        let mut r = at_home(Outlook::NeedsPorts);
        let shared = |r: &Reachability| r.share().unwrap();
        assert_eq!(shared(&r), ("179.104.1.2:7777".into(), Scope::Internet));
        assert_eq!(
            r.alternatives(),
            [("Na mesma rede".into(), "192.168.0.5:7777".into())]
        );

        // O roteador deu outras portas.
        r.external = Some(Ports {
            game: 9000,
            accounts: 9100,
        });
        assert_eq!(shared(&r).0, "179.104.1.2:9000/9100");

        // CGNAT: o IP público não serve para ninguém.
        r.outlook = Outlook::BehindNat;
        assert_eq!(shared(&r), ("192.168.0.5:7777".into(), Scope::Lan));
        r.vpns = vec![VpnAddress {
            name: "Tailscale",
            ip: [100, 100, 1, 2].into(),
        }];
        assert_eq!(
            shared(&r),
            ("100.100.1.2:7777".into(), Scope::Vpn("Tailscale"))
        );
        r.announced = Some("a.tunel.gg:1/b.tunel.gg:2".into());
        assert_eq!(shared(&r).1, Scope::Announced);
        assert_eq!(r.alternatives().len(), 2);
    }

    #[test]
    fn address_shows_the_accounts_port_only_when_needed() {
        let ip = IpAddr::from([1, 2, 3, 4]);
        let with = |game, accounts| address(ip, Ports { game, accounts });
        assert_eq!(with(7777, 7777), "1.2.3.4:7777");
        assert_eq!(with(7777, 7778), "1.2.3.4:7777");
        assert_eq!(with(7777, 9000), "1.2.3.4:7777/9000");
        assert_eq!(
            address("2804:14c::5".parse().unwrap(), SAME),
            "[2804:14c::5]:7777"
        );
    }

    #[test]
    fn explains_what_is_missing() {
        let mut r = at_home(Outlook::NeedsPorts);
        r.error = Some("o roteador não respondeu".into());
        r.other_router = Some([192, 168, 0, 9].into());
        let text = r.steps().join("\n");
        for part in [
            "não respondeu",
            "192.168.0.9",
            "http://192.168.0.1",
            "a porta 7777 (TCP e UDP)",
            "para 192.168.0.5",
            "Tailscale",
        ] {
            assert!(text.contains(part), "falta {part:?} em:\n{text}");
        }
        assert!(at_home(Outlook::Open).steps().is_empty());
        let nat = at_home(Outlook::BehindNat).steps().join("\n");
        assert!(nat.contains("CGNAT") && nat.contains("bridge"));
        let off = Reachability {
            automatic: false,
            ..at_home(Outlook::NeedsPorts)
        };
        assert!(off.steps()[0].contains("desligada"));
    }

    #[test]
    fn someone_from_outside_is_proof() {
        let contact = OutsideContact::default();
        let now = crate::now_unix();
        let outside = IpAddr::from([179, 104, 1, 2]);
        contact.note(Proto::Udp, outside);
        for ours in [[192, 168, 0, 7], [127, 0, 0, 1], [26, 1, 2, 3]] {
            contact.note(Proto::Tcp, ours.into());
        }
        assert!(!contact.recent(now), "só o jogo, as contas não");
        contact.note(Proto::Tcp, outside);
        assert!(contact.recent(now));
        assert!(!contact.recent(now + CONTACT_VALID_SECS + 60));
    }

    #[tokio::test]
    async fn loopback_server_does_not_touch_the_network() {
        let reach = spawn(Settings {
            bind: [127, 0, 0, 1].into(),
            ports: SAME,
            ipv6: false,
            automatic: true,
            discover_public: true,
            announced: None,
            fingerprint: String::new(),
            contact: Arc::default(),
        });
        reach.ready(Duration::from_secs(5)).await;
        let now = reach.current();
        assert_eq!(now.share(), Some(("127.0.0.1:7777".into(), Scope::Lan)));
        assert!(!now.busy);
        reach.shutdown().await;
    }
}
