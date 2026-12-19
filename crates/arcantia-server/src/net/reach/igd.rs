//! UPnP IGD: achar o roteador e redirecionar portas nele.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use igd_next::aio::tokio::{Tokio, search_gateway};
use igd_next::{AddPortError, GatewayIpVersion, PortMappingProtocol, RequestError, SearchOptions};
use tokio::net::{TcpStream, UdpSocket};
use tracing::debug;

use super::{Forward, Proto};

/// Duração pedida ao roteador. É renovada bem antes disso.
const LEASE_SECS: u32 = 60 * 60;
/// O protocolo deixa o aparelho esperar até 3 s para responder.
const SEARCH_TIMEOUT: Duration = Duration::from_millis(4500);
/// Início da descrição dos nossos redirecionamentos no roteador.
const DESCRIPTION: &str = "ARCANTIA";
/// Redirecionamentos lidos ao procurar o dono de uma porta ocupada.
const MAX_ENTRIES: u32 = 200;

type Gateway = igd_next::aio::Gateway<Tokio>;

/// Resultado da busca.
#[derive(Debug, Default)]
pub struct Search {
    router: Option<Gateway>,
    /// Respondeu um aparelho com UPnP que não é o roteador da internet (repetidor, outro roteador
    /// ligado ao switch): abrir portas nele não adiantaria nada.
    pub other: Option<IpAddr>,
}

/// Para onde perguntar: multicast (o normal) e direto ao roteador (há switches e pontos de acesso
/// que não repassam multicast).
pub fn ssdp_targets(router: Option<Ipv4Addr>) -> Vec<SocketAddr> {
    let multicast = SocketAddr::from(([239, 255, 255, 250], 1900));
    let mut targets = vec![multicast];
    targets.extend(router.map(|ip| SocketAddr::from((ip, 1900))));
    targets
}

/// Procura o roteador pela placa de `lan`.
///
/// Prender a busca à placa é essencial: com `0.0.0.0`, em máquinas com placas virtuais (WSL,
/// Hyper-V, VPN) as respostas não chegam.
pub async fn search(
    lan: Ipv4Addr,
    router: Option<Ipv4Addr>,
    public: Option<IpAddr>,
    targets: Vec<SocketAddr>,
) -> Search {
    let mut searches = tokio::task::JoinSet::new();
    for target in targets {
        // Só o roteador da rota padrão e, à parte, o primeiro aparelho que responder.
        if let Some(router) = router {
            searches.spawn(ask_router(lan, router, target));
        }
        searches.spawn(ask(search_options(lan, target)));
    }
    let mut other = None;
    while let Some(found) = searches.join_next().await {
        let Ok(Some(gateway)) = found else { continue };
        let ip = gateway.addr.ip();
        // É o roteador da rota padrão, ou um aparelho que tem mesmo o nosso IP público.
        let trusted = router.is_none_or(|r| IpAddr::V4(r) == ip)
            || (public.is_some() && gateway.get_external_ip().await.ok() == public);
        if trusted {
            return Search {
                router: Some(gateway),
                other: None,
            };
        }
        debug!(aparelho = %ip, "UPnP de um aparelho que não é o roteador da internet; ignorado");
        other = Some(ip);
    }
    Search {
        router: None,
        other,
    }
}

fn search_options(bind: Ipv4Addr, target: SocketAddr) -> SearchOptions {
    let mut options = SearchOptions::default();
    options.bind_addr = SocketAddr::from((bind, 0));
    options.broadcast_address = target;
    options.timeout = Some(SEARCH_TIMEOUT);
    options.single_search_timeout = Some(SEARCH_TIMEOUT);
    options.gateway_ip_version = GatewayIpVersion::V4;
    options.allowed_gateway_ips = vec![target.ip()];
    options
}

async fn ask(options: SearchOptions) -> Option<Gateway> {
    search_gateway(options)
        .await
        .inspect_err(|e| debug!("busca UPnP: {e}"))
        .ok()
}

/// Busca que só ouve `router`. A biblioteca fica com o primeiro aparelho que responder, e numa rede
/// com repetidor ou segundo roteador ele pode não ser o certo: as respostas passam por um filtro.
async fn ask_router(lan: Ipv4Addr, router: Ipv4Addr, target: SocketAddr) -> Option<Gateway> {
    let filter = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.ok()?;
    let network = UdpSocket::bind((lan, 0)).await.ok()?;
    let mut options = search_options(Ipv4Addr::LOCALHOST, filter.local_addr().ok()?);
    options.allowed_gateway_ips = vec![router.into()];
    let relay = async {
        let (mut request, mut response) = ([0u8; 1500], [0u8; 1500]);
        let mut client = None;
        loop {
            tokio::select! {
                received = filter.recv_from(&mut request) => {
                    if let Ok((len, from)) = received {
                        client = Some(from);
                        let _ = network.send_to(&request[..len], target).await;
                    }
                }
                // Erros são passageiros: no Windows, o destino recusou um envio anterior.
                received = network.recv_from(&mut response) => {
                    if let (Ok((len, from)), Some(client)) = (received, client)
                        && from.ip() == router
                    {
                        let _ = filter.send_to(&response[..len], client).await;
                    }
                }
            }
        }
    };
    tokio::select! {
        found = ask(options) => found,
        () = relay => None,
    }
}

impl Search {
    /// Abre as portas de `wanted` no roteador encontrado. `None` = nenhum roteador com UPnP.
    pub async fn open(self, lan: Ipv4Addr, wanted: &[Forward]) -> Option<Result<Igd, String>> {
        let mut igd = Igd {
            gateway: self.router?,
            lan,
            lease: LEASE_SECS,
            forwards: Vec::new(),
        };
        for &forward in wanted {
            match igd.add(forward).await {
                Ok((opened, ours)) => igd.forwards.push((opened, ours)),
                Err(e) => {
                    igd.close().await;
                    return Some(Err(format!(
                        "o roteador recusou abrir {} {}: {e}",
                        forward.proto, forward.internal
                    )));
                }
            }
        }
        Some(Ok(igd))
    }
}

/// Portas abertas num roteador.
#[derive(Debug)]
pub struct Igd {
    gateway: Gateway,
    lan: Ipv4Addr,
    /// `0` = permanente (alguns roteadores só aceitam assim).
    lease: u32,
    /// Cada redirecionamento e se fomos nós que criamos (só esses são removidos).
    forwards: Vec<(Forward, bool)>,
}

impl Igd {
    pub fn forwards(&self) -> impl Iterator<Item = Forward> + '_ {
        self.forwards.iter().map(|&(f, _)| f)
    }

    pub async fn external_ip(&self) -> Option<IpAddr> {
        self.gateway.get_external_ip().await.ok()
    }

    /// Repete os pedidos: renova o prazo e recria o que se perdeu se o roteador reiniciou.
    pub async fn renew(&mut self) -> Result<(), String> {
        for i in 0..self.forwards.len() {
            let (forward, ours) = self.forwards[i];
            let (renewed, _) = self.add(forward).await?;
            self.forwards[i] = (renewed, ours || renewed != forward);
        }
        Ok(())
    }

    pub async fn close(&self) {
        for (f, _) in self.forwards.iter().filter(|(_, ours)| *ours) {
            if let Err(e) = self.gateway.remove_port(f.proto.into(), f.external).await {
                debug!(porta = f.external, "remoção UPnP falhou: {e}");
            }
        }
    }

    /// Cria (ou renova) um redirecionamento. Devolve como ficou e se é nosso.
    async fn add(&mut self, forward: Forward) -> Result<(Forward, bool), String> {
        match self.request(forward).await {
            Ok(()) => return Ok((forward, true)),
            Err(AddPortError::PortInUse) => {}
            Err(e) => return Err(describe(&e)),
        }
        // A porta já está redirecionada. Para quem?
        if let Some((client, port, description)) = self.owner(forward).await {
            if client == self.lan.to_string() && port == forward.internal {
                // Nossa (desta execução ou de uma que caiu) ou feita à mão.
                return Ok((forward, description.starts_with(DESCRIPTION)));
            }
            if description.starts_with(DESCRIPTION) && !answers(&client, port).await {
                // Sobra de quando esta máquina tinha outro IP (ou de um servidor que se foi).
                debug!(%client, porta = forward.external, "removendo redirecionamento abandonado");
                let removed = self
                    .gateway
                    .remove_port(forward.proto.into(), forward.external)
                    .await;
                if removed.is_ok() && self.request(forward).await.is_ok() {
                    return Ok((forward, true));
                }
            }
        }
        // De outro aparelho: usa uma porta de fora diferente (ela vai no endereço divulgado).
        let external = self
            .gateway
            .add_any_port(
                forward.proto.into(),
                self.local(forward),
                self.lease,
                &description(forward),
            )
            .await
            .map_err(|e| format!("a porta já é usada por outro aparelho e não há outra: {e}"))?;
        Ok((
            Forward {
                external,
                ..forward
            },
            true,
        ))
    }

    async fn request(&mut self, forward: Forward) -> Result<(), AddPortError> {
        let first = self.request_for(forward, self.lease).await;
        match &first {
            Ok(()) | Err(AddPortError::PortInUse | AddPortError::ActionNotAuthorized) => first,
            // Há roteadores que só aceitam prazo permanente e respondem com erros variados.
            Err(_) if self.lease != 0 => match self.request_for(forward, 0).await {
                Ok(()) => {
                    self.lease = 0;
                    Ok(())
                }
                Err(AddPortError::PortInUse) => Err(AddPortError::PortInUse),
                Err(_) => first,
            },
            Err(_) => first,
        }
    }

    async fn request_for(&self, forward: Forward, lease: u32) -> Result<(), AddPortError> {
        self.gateway
            .add_port(
                forward.proto.into(),
                forward.external,
                self.local(forward),
                lease,
                &description(forward),
            )
            .await
    }

    fn local(&self, forward: Forward) -> SocketAddr {
        SocketAddr::from((self.lan, forward.internal))
    }

    /// Aparelho, porta interna e descrição do redirecionamento de uma porta externa.
    async fn owner(&self, forward: Forward) -> Option<(String, u16, String)> {
        let proto = PortMappingProtocol::from(forward.proto);
        for index in 0..MAX_ENTRIES {
            let entry = self
                .gateway
                .get_generic_port_mapping_entry(index)
                .await
                .ok()?;
            if entry.external_port == forward.external && entry.protocol == proto {
                return Some((
                    entry.internal_client,
                    entry.internal_port,
                    entry.port_mapping_description,
                ));
            }
        }
        None
    }
}

fn description(forward: Forward) -> String {
    format!("{DESCRIPTION} {} {}", forward.proto, forward.internal)
}

/// Ainda há um servidor lá? (Ele atende TCP também na porta do jogo.)
async fn answers(client: &str, port: u16) -> bool {
    let connect = TcpStream::connect((client, port));
    matches!(
        tokio::time::timeout(Duration::from_millis(1500), connect).await,
        Ok(Ok(_))
    )
}

impl From<Proto> for PortMappingProtocol {
    fn from(p: Proto) -> Self {
        match p {
            Proto::Udp => Self::UDP,
            Proto::Tcp => Self::TCP,
        }
    }
}

fn describe(e: &AddPortError) -> String {
    match e {
        AddPortError::ActionNotAuthorized => "pedido não autorizado pelo roteador".into(),
        AddPortError::PortInUse => "porta já usada por outro aparelho".into(),
        AddPortError::RequestError(RequestError::ErrorCode(code, text)) => {
            format!("erro {code} ({text})")
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    const LAN: Ipv4Addr = Ipv4Addr::LOCALHOST;

    #[derive(Debug, Clone, PartialEq)]
    struct Entry {
        proto: String,
        external: u16,
        client: String,
        internal: u16,
        description: String,
    }

    fn entry(proto: &str, external: u16, client: &str, internal: u16, description: &str) -> Entry {
        Entry {
            proto: proto.into(),
            external,
            client: client.into(),
            internal,
            description: description.into(),
        }
    }

    /// Roteador de mentira: SSDP + HTTP/SOAP, com as respostas que os de verdade dão.
    #[derive(Debug, Default)]
    struct FakeRouter {
        entries: Mutex<Vec<Entry>>,
        only_permanent: bool,
        refuses: bool,
    }

    const EXTERNAL_IP: [u8; 4] = [179, 104, 1, 2];

    /// Texto da primeira etiqueta `name` (sem importar atributos).
    fn tag<'a>(xml: &'a str, name: &str) -> &'a str {
        let Some(start) = xml.find(&format!("<{name}")) else {
            return "";
        };
        let rest = &xml[start..];
        let rest = &rest[rest.find('>').unwrap() + 1..];
        &rest[..rest.find('<').unwrap()]
    }

    fn fault(code: u16) -> (u16, String) {
        let body = format!(
            "<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><s:Fault>\
             <faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail>\
             <UPnPError xmlns=\"urn:schemas-upnp-org:control-1-0\"><errorCode>{code}</errorCode>\
             <errorDescription>erro</errorDescription></UPnPError></detail></s:Fault></s:Body>\
             </s:Envelope>"
        );
        (500, body)
    }

    fn answer(action: &str, content: &str) -> (u16, String) {
        let body = format!(
            "<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body>\
             <u:{action}Response xmlns:u=\"urn:schemas-upnp-org:service:WANIPConnection:1\">\
             {content}</u:{action}Response></s:Body></s:Envelope>"
        );
        (200, body)
    }

    impl FakeRouter {
        fn soap(&self, body: &str) -> (u16, String) {
            let mut entries = self.entries.lock().unwrap();
            let external = tag(body, "NewExternalPort").parse().unwrap_or(0);
            let proto = tag(body, "NewProtocol").to_owned();
            let at = entries
                .iter()
                .position(|e| e.external == external && e.proto == proto);
            if body.contains(":GetExternalIPAddress") {
                let ip = Ipv4Addr::from(EXTERNAL_IP);
                let ip = format!("<NewExternalIPAddress>{ip}</NewExternalIPAddress>");
                answer("GetExternalIPAddress", &ip)
            } else if body.contains(":AddPortMapping") {
                let new = entry(
                    &proto,
                    external,
                    tag(body, "NewInternalClient"),
                    tag(body, "NewInternalPort").parse().unwrap(),
                    tag(body, "NewPortMappingDescription"),
                );
                if self.refuses {
                    return fault(606);
                }
                if self.only_permanent && tag(body, "NewLeaseDuration") != "0" {
                    return fault(402);
                }
                match at {
                    Some(i) if entries[i].client != new.client => return fault(718),
                    Some(i) => entries[i] = new,
                    None => entries.push(new),
                }
                answer("AddPortMapping", "")
            } else if body.contains(":DeletePortMapping") {
                let Some(i) = at else {
                    return fault(714);
                };
                entries.remove(i);
                answer("DeletePortMapping", "")
            } else if body.contains(":GetGenericPortMappingEntry") {
                let index: usize = tag(body, "NewPortMappingIndex").parse().unwrap();
                let Some(e) = entries.get(index) else {
                    return fault(713);
                };
                let content = format!(
                    "<NewRemoteHost></NewRemoteHost>\
                     <NewExternalPort>{}</NewExternalPort><NewProtocol>{}</NewProtocol>\
                     <NewInternalPort>{}</NewInternalPort><NewInternalClient>{}</NewInternalClient>\
                     <NewEnabled>1</NewEnabled>\
                     <NewPortMappingDescription>{}</NewPortMappingDescription>\
                     <NewLeaseDuration>0</NewLeaseDuration>",
                    e.external, e.proto, e.internal, e.client, e.description
                );
                answer("GetGenericPortMappingEntry", &content)
            } else {
                fault(401)
            }
        }

        fn reply(&self, head: &str, body: &str) -> (u16, String) {
            if head.starts_with("GET /desc.xml") {
                (200, device_xml())
            } else if head.starts_with("GET /scpd.xml") {
                (200, schema_xml())
            } else {
                self.soap(body)
            }
        }

        /// Sobe o roteador; devolve o endereço SSDP dele.
        async fn start(self: Arc<Self>) -> SocketAddr {
            let http = TcpListener::bind((LAN, 0)).await.unwrap();
            let port = http.local_addr().unwrap().port();
            tokio::spawn(async move {
                while let Ok((mut tcp, _)) = http.accept().await {
                    let router = self.clone();
                    tokio::spawn(async move {
                        let Some((head, body)) = read_request(&mut tcp).await else {
                            return;
                        };
                        let (status, body) = router.reply(&head, &body);
                        let len = body.len();
                        let reply = format!(
                            "HTTP/1.1 {status} X\r\nContent-Type: text/xml\r\n\
                             Content-Length: {len}\r\nConnection: close\r\n\r\n{body}"
                        );
                        let _ = tcp.write_all(reply.as_bytes()).await;
                    });
                }
            });
            let ssdp = UdpSocket::bind((LAN, 0)).await.unwrap();
            let addr = ssdp.local_addr().unwrap();
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                loop {
                    // No Windows, responder a quem já fechou a porta vira erro na leitura.
                    let Ok((_, from)) = ssdp.recv_from(&mut buf).await else {
                        continue;
                    };
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\n\
                         ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\
                         LOCATION: http://127.0.0.1:{port}/desc.xml\r\n\r\n"
                    );
                    let _ = ssdp.send_to(reply.as_bytes(), from).await;
                }
            });
            addr
        }
    }

    async fn read_request(tcp: &mut TcpStream) -> Option<(String, String)> {
        let mut raw = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = tcp.read(&mut buf).await.ok().filter(|&n| n > 0)?;
            raw.extend(&buf[..n]);
            let text = String::from_utf8_lossy(&raw).into_owned();
            let Some((head, body)) = text.split_once("\r\n\r\n") else {
                continue;
            };
            let len = head
                .lines()
                .filter_map(|l| l.split_once(':'))
                .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                .map_or(0usize, |(_, v)| v.trim().parse().unwrap());
            if body.len() >= len {
                return Some((head.to_owned(), body.to_owned()));
            }
        }
    }

    fn device_xml() -> String {
        let service = "<serviceList><service>\
            <serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>\
            <serviceId>urn:upnp-org:serviceId:WANIPConn1</serviceId><controlURL>/ctl</controlURL>\
            <eventSubURL>/evt</eventSubURL><SCPDURL>/scpd.xml</SCPDURL></service></serviceList>";
        let device = |kind: &str, inner: &str| {
            format!(
                "<device><deviceType>urn:schemas-upnp-org:device:{kind}:1</deviceType>{inner}</device>"
            )
        };
        let list = |inner: String| format!("<deviceList>{inner}</deviceList>");
        let connection = list(device("WANConnectionDevice", service));
        let wan = list(device("WANDevice", &connection));
        let root = device("InternetGatewayDevice", &wan);
        format!(
            "<?xml version=\"1.0\"?><root xmlns=\"urn:schemas-upnp-org:device-1-0\">{root}</root>"
        )
    }

    fn schema_xml() -> String {
        let action = |name: &str, arguments: &[&str]| {
            let list: String = arguments
                .iter()
                .map(|a| format!("<argument><name>{a}</name><direction>in</direction></argument>"))
                .collect();
            format!("<action><name>{name}</name><argumentList>{list}</argumentList></action>")
        };
        let add = action(
            "AddPortMapping",
            &[
                "NewRemoteHost",
                "NewExternalPort",
                "NewProtocol",
                "NewInternalPort",
                "NewInternalClient",
                "NewEnabled",
                "NewPortMappingDescription",
                "NewLeaseDuration",
            ],
        );
        let delete = action(
            "DeletePortMapping",
            &["NewRemoteHost", "NewExternalPort", "NewProtocol"],
        );
        format!(
            "<?xml version=\"1.0\"?><scpd xmlns=\"urn:schemas-upnp-org:service-1-0\">\
             <actionList>{add}{delete}</actionList></scpd>"
        )
    }

    const WANTED: [Forward; 2] = [
        Forward::new(Proto::Udp, 7777),
        Forward::new(Proto::Tcp, 7777),
    ];

    async fn open(router: &Arc<FakeRouter>) -> Result<Igd, String> {
        let ssdp = router.clone().start().await;
        search(LAN, Some(LAN), None, vec![ssdp])
            .await
            .open(LAN, &WANTED)
            .await
            .expect("roteador encontrado")
    }

    fn external(igd: &Igd) -> Vec<(Proto, u16)> {
        igd.forwards().map(|f| (f.proto, f.external)).collect()
    }

    #[tokio::test]
    async fn opens_renews_after_a_reboot_and_closes() {
        let router = Arc::new(FakeRouter::default());
        let mut igd = open(&router).await.unwrap();
        assert_eq!(external(&igd), [(Proto::Udp, 7777), (Proto::Tcp, 7777)]);
        assert_eq!(igd.external_ip().await, Some(EXTERNAL_IP.into()));
        assert_eq!(router.entries.lock().unwrap().len(), 2);

        router.entries.lock().unwrap().clear(); // reiniciou
        igd.renew().await.unwrap();
        assert_eq!(router.entries.lock().unwrap().len(), 2);
        igd.close().await;
        assert!(router.entries.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn falls_back_to_permanent_leases_and_explains_refusals() {
        let permanent = Arc::new(FakeRouter {
            only_permanent: true,
            ..FakeRouter::default()
        });
        assert_eq!(open(&permanent).await.unwrap().lease, 0);

        let closed = Arc::new(FakeRouter {
            refuses: true,
            ..FakeRouter::default()
        });
        let error = open(&closed).await.unwrap_err();
        assert!(error.contains("recusou abrir UDP 7777"), "{error}");
    }

    #[tokio::test]
    async fn handles_ports_already_taken() {
        // UDP: console de jogos. TCP: sobra nossa de um IP que não responde mais.
        let console = entry("UDP", 7777, "127.0.0.9", 7777, "Console");
        let stale = entry("TCP", 7777, "127.0.0.8", 1, "ARCANTIA TCP 7777");
        let router = Arc::new(FakeRouter {
            entries: Mutex::new(vec![console.clone(), stale]),
            ..FakeRouter::default()
        });
        let igd = open(&router).await.unwrap();
        let ports = external(&igd);
        assert_ne!(ports[0].1, 7777, "outra porta de fora");
        assert_eq!(ports[1], (Proto::Tcp, 7777), "a sobra foi removida");
        igd.close().await;
        assert_eq!(
            *router.entries.lock().unwrap(),
            [console],
            "o que é dos outros fica"
        );
    }

    #[tokio::test]
    async fn ignores_a_router_that_is_not_ours() {
        let router = Arc::new(FakeRouter::default());
        let ssdp = router.clone().start().await;
        let real: Ipv4Addr = [192, 0, 2, 1].into();
        let found = search(LAN, Some(real), None, vec![ssdp]).await;
        assert!(found.router.is_none());
        assert_eq!(found.other, Some(IpAddr::V4(LAN)));
        // A não ser que ele tenha mesmo o nosso IP público.
        let found = search(LAN, Some(real), Some(EXTERNAL_IP.into()), vec![ssdp]).await;
        assert!(found.router.is_some() && found.other.is_none());
    }
}
