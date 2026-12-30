//! A conversa com o Home Assistant, em uma linha de execução própria.
use crate::casa::Pedido;
use crate::cofre::{Acesso, Tipo};
use crate::entrada::{renovar, Falha, Passe};
use crate::estados::{Estados, Novidade};
use crate::formato::{Formato, Traducoes};
use crate::textos::{idioma, T};
use crate::web::partes;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Error, Message, WebSocket};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situacao {
    SemAcesso,
    Conectando,
    Conectado,
    SemConexao,
    /// O Home Assistant não aceita mais o acesso que se tinha.
    Vencido,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Aviso {
    Situacao(Situacao),
    Tudo(Value),
    Mudou(Value),
    /// Os cadastros de cômodos, aparelhos e entidades.
    Fichas(Box<[Value; 3]>),
    /// Os painéis do dono, na ordem, e os ícones de cada tipo de item.
    Icones(Box<(Vec<Value>, Value)>),
    Formato(Formato),
    Textos(Traducoes),
    /// Um item trocou de identificador: o de antes e o de agora.
    Renomeado(String, String),
    /// Um pedido para este item não foi aceito, e por quê: o que a tela mostra dele precisa voltar ao que era.
    Recusado(String, String),
}
#[derive(Clone, Debug)]
pub enum Ordem {
    /// Entrar com este acesso ou, sem nenhum, sair e esquecer o que havia.
    Acesso(Option<Acesso>),
    Fazer(Pedido),
    /// O computador voltou da suspensão: a conexão que parece aberta pode já não existir.
    Acordou,
}

type Meio = WebSocket<MaybeTlsStream<TcpStream>>;

/// `http://casa:8123/` vira o endereço do WebSocket, com o host e a porta para conectar.
fn endereco(url: &str) -> Option<(String, String, u16)> {
    let p = partes(url)?;
    let resto = url.trim().trim_end_matches('/').split_once("://")?.1;
    Some((format!("{}://{resto}/api/websocket", if p.seguro { "wss" } else { "ws" }), p.host, p.porta))
}

enum Fim {
    Caiu,
    Recusado,
    Outro(Option<Acesso>),
    Sair,
}

const LEITURA: Duration = Duration::from_millis(120);
const PULSO: Duration = Duration::from_secs(25);
const SILENCIO: Duration = Duration::from_secs(60);
/// Quanto o servidor tem para responder quando o computador acorda.
const RESPOSTA: Duration = Duration::from_secs(5);
/// Uma mudança no cadastro costuma vir em vários avisos: espera-se pelo último, como no painel oficial.
const JUNTAR: Duration = Duration::from_millis(500);
/// Uma conexão mais curta que isto não conta como sucesso, para não insistir sem pausa com quem aceita e derruba.
const FIRME: Duration = Duration::from_secs(10);

fn conectar(url: &str) -> Option<Meio> {
    let (ws, host, porta) = endereco(url)?;
    let tcp = (host.as_str(), porta).to_socket_addrs().ok()?.find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(4)).ok())?;
    tcp.set_read_timeout(Some(Duration::from_secs(6))).ok()?;
    tcp.set_write_timeout(Some(Duration::from_secs(6))).ok()?;
    let _ = tcp.set_nodelay(true);
    Some(tungstenite::client_tls(ws, tcp).ok()?.0)
}
fn tempo(m: &Meio, t: Duration) {
    let _ = match m.get_ref() {
        MaybeTlsStream::Plain(s) => s.set_read_timeout(Some(t)),
        MaybeTlsStream::NativeTls(s) => s.get_ref().set_read_timeout(Some(t)),
        _ => Ok(()),
    };
}
/// O que chegou até agora, talvez nada. Uma mensagem pode trazer uma lista de outras; uma que não se entende encerra a conversa.
fn ler(m: &mut Meio) -> Result<Vec<Value>, ()> {
    match m.read() {
        Ok(Message::Text(t)) => match serde_json::from_str(&t) {
            Ok(Value::Array(v)) => Ok(v),
            Ok(v) => Ok(vec![v]),
            Err(_) => Err(()),
        },
        Ok(Message::Close(_)) => Err(()),
        Ok(_) => Ok(vec![]),
        Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(vec![]),
        Err(_) => Err(()),
    }
}

/// A conexão e o número da última mensagem, que só pode crescer.
struct Fala(Meio, u64);
impl Fala {
    /// Devolve o número com que a resposta vem.
    fn mandar(&mut self, mut v: Value) -> Result<u64, Fim> {
        self.1 += 1;
        v["id"] = json!(self.1);
        self.0.send(Message::text(v.to_string())).map_err(|_| Fim::Caiu)?;
        Ok(self.1)
    }
    fn perguntar(&mut self, para: Para, perguntas: Vec<Value>) -> Result<Lote, Fim> {
        let (primeira, n) = (self.1 + 1, perguntas.len());
        for p in perguntas {
            self.mandar(p)?;
        }
        Ok(Lote { para, primeira, respostas: vec![None; n], faltam: n })
    }
}
fn entrar(m: &mut Meio, token: &str) -> Result<(), Fim> {
    let ate = Instant::now() + Duration::from_secs(8);
    while Instant::now() < ate {
        for v in ler(m).map_err(|_| Fim::Caiu)? {
            match v["type"].as_str() {
                Some("auth_required") => m.send(Message::text(json!({ "type": "auth", "access_token": token }).to_string())).map_err(|_| Fim::Caiu)?,
                Some("auth_ok") => return Ok(()),
                Some("auth_invalid") => return Err(Fim::Recusado),
                _ => {}
            }
        }
    }
    Err(Fim::Caiu)
}

/// As listas que se releem quando mudam: três cadastros e os painéis do dono.
const LISTAS: [(&str, &str); 4] = [
    ("area_registry_updated", "config/area_registry/list"),
    ("device_registry_updated", "config/device_registry/list"),
    ("entity_registry_updated", "config/entity_registry/list_for_display"),
    ("lovelace_updated", "lovelace/dashboards/list"),
];
const ENTIDADES: usize = 2;
const PAINEIS: usize = 3;

/// O que se faz quando um lote de perguntas acaba de ser respondido.
enum Para {
    /// Quais cadastros foram pedidos.
    Fichas(Vec<usize>),
    /// A lista de painéis; falta ler cada um.
    Paineis,
    Icones,
    /// Os ícones de cada tipo de item.
    Tipos,
    Textos,
    /// A tradução de uma recusa: o item e o erro.
    Motivo(String, Value),
}
/// Perguntas a caminho. Uma resposta negada fica vazia e não impede as outras.
struct Lote {
    para: Para,
    primeira: u64,
    respostas: Vec<Option<Value>>,
    faltam: usize,
}
impl Lote {
    fn tem(&self, n: u64) -> bool {
        (self.primeira..self.primeira + self.respostas.len() as u64).contains(&n)
    }
}

/// O que explica uma recusa: a tradução do servidor, o texto dele ou o nosso.
fn motivo(erro: &Value, traducoes: &Value) -> String {
    let chave = format!("component.{}.exceptions.{}.message", erro["translation_domain"].as_str().unwrap_or(""), erro["translation_key"].as_str().unwrap_or(""));
    if let Some(t) = traducoes["resources"][&chave].as_str() {
        let trocas = erro["translation_placeholders"].as_object().into_iter().flatten();
        return trocas.fold(t.to_string(), |t, (k, v)| t.replace(&format!("{{{k}}}"), &v.as_str().map_or_else(|| v.to_string(), String::from)));
    }
    erro["message"].as_str().filter(|m| !m.trim().is_empty()).unwrap_or(T::NaoAceitou.s()).into()
}

/// `entrou` recebe a hora em que o acesso foi aceito.
fn sessao(url: &str, token: &str, ordens: &Receiver<Ordem>, avisar: &impl Fn(Aviso), entrou: &mut Option<Instant>) -> Result<(), Fim> {
    let mut m = conectar(url).ok_or(Fim::Caiu)?;
    entrar(&mut m, token)?;
    *entrou = Some(Instant::now());
    // O que se clicou antes de haver conexão não pode acontecer agora.
    loop {
        match ordens.try_recv() {
            Ok(Ordem::Acesso(a)) => return Err(Fim::Outro(a)),
            Ok(Ordem::Fazer(p)) => avisar(descartado(p)),
            Ok(Ordem::Acordou) => {}
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => return Err(Fim::Sair),
        }
    }
    tempo(&m, LEITURA);
    let mut f = Fala(m, 0);
    // Primeiro ouvir e depois perguntar, para nenhuma mudança cair entre os dois.
    f.mandar(json!({ "type": "supported_features", "features": { "coalesce_messages": 1 } }))?;
    let itens = f.mandar(json!({ "type": "subscribe_entities" }))?;
    let mut avisos = [0; LISTAS.len()];
    for (n, (evento, _)) in avisos.iter_mut().zip(LISTAS) {
        *n = f.mandar(json!({ "type": "subscribe_events", "event_type": evento }))?;
    }
    let perfil = f.mandar(json!({ "type": "frontend/subscribe_user_data", "key": "language" }))?;
    let lista = |i: usize| json!({ "type": LISTAS[i].1 });
    let mut lotes = vec![
        f.perguntar(Para::Fichas(vec![0, 1, 2]), vec![lista(0), lista(1), lista(2)])?,
        f.perguntar(Para::Tipos, vec![json!({ "type": "frontend/get_icons", "category": "entity_component" })])?,
        f.perguntar(Para::Paineis, vec![lista(PAINEIS)])?,
        f.perguntar(Para::Textos, ["entity_component", "entity"].map(|c| json!({ "type": "frontend/get_translations", "language": idioma().codigo(), "category": c })).into())?,
    ];

    let mut estados = Estados::default();
    let mut fichas = [Value::Null, Value::Null, Value::Null];
    let (mut paineis, mut tipos) = (None, None);
    // Quando reler cada lista.
    let mut reler: [Option<Instant>; LISTAS.len()] = [None; LISTAS.len()];
    // De que item é cada comando sem resposta.
    let mut pedidos: HashMap<u64, String> = HashMap::new();
    let (mut ouvido, mut pulso) = (Instant::now(), Instant::now());
    let mut exige: Option<Instant> = None;
    loop {
        loop {
            match ordens.try_recv() {
                Ok(Ordem::Acesso(a)) => return Err(Fim::Outro(a)),
                Ok(Ordem::Fazer(p)) => {
                    if let Some(v) = p.json() {
                        pedidos.insert(f.mandar(v)?, p.id().into());
                    }
                }
                Ok(Ordem::Acordou) => {
                    f.mandar(json!({ "type": "ping" }))?;
                    exige = Some(Instant::now() + RESPOSTA);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Err(Fim::Sair),
            }
        }
        if pulso.elapsed() > PULSO {
            pulso = Instant::now();
            f.mandar(json!({ "type": "ping" }))?;
        }
        if ouvido.elapsed() > SILENCIO || exige.is_some_and(|t| Instant::now() > t) {
            return Err(Fim::Caiu);
        }
        for (i, quando) in reler.iter_mut().enumerate() {
            if quando.take_if(|t| Instant::now() >= *t).is_some() {
                lotes.push(f.perguntar(if i == PAINEIS { Para::Paineis } else { Para::Fichas(vec![i]) }, vec![lista(i)])?);
            }
        }
        for v in ler(&mut f.0).map_err(|_| Fim::Caiu)? {
            (ouvido, exige) = (Instant::now(), None);
            let Some(n) = v["id"].as_u64() else { continue };
            let certo = v["success"] == true;
            match v["type"].as_str() {
                Some("event") if n == itens => match estados.aplicar(&v["event"]) {
                    Novidade::Tudo(t) => {
                        avisar(Aviso::Tudo(t));
                        avisar(Aviso::Situacao(Situacao::Conectado));
                    }
                    Novidade::Mudou(m) => m.into_iter().for_each(|x| avisar(Aviso::Mudou(x))),
                },
                Some("event") if n == perfil => avisar(Aviso::Formato(Formato::ler(&v["event"]["value"]))),
                Some("event") => {
                    let Some(i) = avisos.iter().position(|a| *a == n) else { continue };
                    reler[i] = Some(Instant::now() + JUNTAR);
                    let d = &v["event"]["data"];
                    if let (ENTIDADES, Some(antes), Some(depois)) = (i, d["old_entity_id"].as_str(), d["entity_id"].as_str()) {
                        if antes != depois {
                            avisar(Aviso::Renomeado(antes.into(), depois.into()));
                        }
                    }
                }
                // Sem os estados não há o que mostrar; o resto só faz falta.
                Some("result") if n == itens && !certo => return Err(Fim::Caiu),
                Some("result") => {
                    if let Some(id) = pedidos.remove(&n) {
                        let erro = &v["error"];
                        if certo {
                        } else if let (Some(d), Some(_)) = (erro["translation_domain"].as_str(), erro["translation_key"].as_str()) {
                            let pergunta = json!({ "type": "frontend/get_translations", "language": idioma().codigo(), "category": "exceptions", "integration": d });
                            lotes.push(f.perguntar(Para::Motivo(id, erro.clone()), vec![pergunta])?);
                        } else {
                            avisar(Aviso::Recusado(id, motivo(erro, &Value::Null)));
                        }
                        continue;
                    }
                    let Some(i) = lotes.iter().position(|l| l.tem(n)) else { continue };
                    let l = &mut lotes[i];
                    let onde = (n - l.primeira) as usize;
                    l.respostas[onde] = certo.then(|| v["result"].clone());
                    l.faltam -= 1;
                    if l.faltam > 0 {
                        continue;
                    }
                    let Lote { para, mut respostas, .. } = lotes.remove(i);
                    match para {
                        Para::Fichas(quais) => {
                            // Uma lista que desta vez foi negada fica como estava.
                            for (q, r) in quais.into_iter().zip(respostas) {
                                fichas[q] = r.unwrap_or_else(|| fichas[q].take());
                            }
                            avisar(Aviso::Fichas(Box::new(fichas.clone())));
                        }
                        Para::Paineis => {
                            // O último é o painel padrão, que a lista nem sempre traz.
                            let lista = respostas[0].take().unwrap_or_default();
                            let quais = lista.as_array().into_iter().flatten().map(|p| p["url_path"].clone()).chain([Value::Null]);
                            let perguntas = quais.map(|u| json!({ "type": "lovelace/config", "url_path": u })).collect();
                            lotes.push(f.perguntar(Para::Icones, perguntas)?);
                        }
                        Para::Icones => paineis = Some(respostas.into_iter().map(Option::unwrap_or_default).collect::<Vec<_>>()),
                        Para::Tipos => tipos = Some(respostas[0].take().unwrap_or_default()),
                        Para::Textos => avisar(Aviso::Textos(Traducoes::ler(&respostas.into_iter().flatten().collect::<Vec<_>>()))),
                        Para::Motivo(id, erro) => avisar(Aviso::Recusado(id, motivo(&erro, &respostas[0].take().unwrap_or_default()))),
                    }
                    if let (Some(_), Some(t)) = (&paineis, &tipos) {
                        avisar(Aviso::Icones(Box::new((paineis.take().unwrap_or_default(), t.clone()))));
                    }
                }
                _ => {}
            }
        }
    }
}
fn descartado(p: Pedido) -> Aviso {
    Aviso::Recusado(p.id().into(), T::SemConexaoComACasa.s().into())
}

/// Quanto esperar antes da próxima tentativa: como a biblioteca oficial no começo e, com a casa fora há mais de um minuto, cada vez menos insistente.
fn espera(tentativa: u32, fora: Duration) -> Duration {
    if fora > Duration::from_secs(60) {
        return (fora / 6).clamp(Duration::from_secs(5), Duration::from_secs(30));
    }
    Duration::from_secs(tentativa.min(5) as u64)
}

/// Fica nisto até `ordens` fechar.
pub fn rodar(mut acesso: Option<Acesso>, ordens: Receiver<Ordem>, avisar: impl Fn(Aviso)) {
    let mut passe: Option<Passe> = None;
    // Se o acesso foi recusado logo depois de renovado, não há o que tentar.
    let mut recusado = false;
    let mut fora: Option<Instant> = None;
    let mut tentativa = 0;
    loop {
        let Some(a) = &acesso else {
            match ordens.recv() {
                Ok(Ordem::Acesso(a)) => acesso = a,
                Ok(Ordem::Fazer(p)) => avisar(descartado(p)),
                Ok(Ordem::Acordou) => {}
                Err(_) => return,
            }
            (passe, recusado, fora, tentativa) = (None, false, None, 0);
            continue;
        };
        if fora.is_none() {
            avisar(Aviso::Situacao(Situacao::Conectando));
        }
        let mut entrou = None;
        let token = match a.tipo {
            Tipo::Token => Ok(a.segredo.clone()),
            Tipo::Login => {
                if passe.as_ref().is_some_and(|p| p.vence < Instant::now() + Duration::from_secs(60)) {
                    passe = None;
                }
                let novo = if passe.is_none() { renovar(a).map(|p| passe = Some(p)) } else { Ok(()) };
                match (novo, &passe) {
                    (Err(Falha::Negado), _) => {
                        recusado = true;
                        Err(Fim::Recusado)
                    }
                    (Ok(()), Some(p)) => Ok(p.token.clone()),
                    _ => Err(Fim::Caiu),
                }
            }
        };
        let fim = match token.and_then(|t| sessao(&a.url, &t, &ordens, &avisar, &mut entrou)) {
            Err(f) => f,
            Ok(()) => Fim::Caiu,
        };
        if entrou.is_some() {
            recusado = false;
        }
        match fim {
            Fim::Sair => return,
            Fim::Outro(n) => {
                acesso = n;
                (passe, recusado, fora, tentativa) = (None, false, None, 0);
            }
            Fim::Recusado if a.tipo == Tipo::Login && !recusado => {
                recusado = true;
                passe = None;
            }
            // Insistir com um acesso errado faz o Home Assistant bloquear este endereço.
            Fim::Recusado => {
                acesso = None;
                avisar(Aviso::Situacao(Situacao::Vencido));
            }
            Fim::Caiu => {
                if entrou.is_some_and(|t| t.elapsed() > FIRME) {
                    (fora, tentativa) = (None, 0);
                }
                avisar(Aviso::Situacao(Situacao::SemConexao));
                let desde = *fora.get_or_insert_with(Instant::now);
                let ate = Instant::now() + espera(tentativa, desde.elapsed());
                tentativa += 1;
                while let Some(falta) = ate.checked_duration_since(Instant::now()) {
                    match ordens.recv_timeout(falta) {
                        Ok(Ordem::Acesso(n)) => {
                            acesso = n;
                            (passe, recusado, fora, tentativa) = (None, false, None, 0);
                            break;
                        }
                        Ok(Ordem::Acordou) => {
                            (fora, tentativa) = (Some(Instant::now()), 0);
                            break;
                        }
                        // Um clique de agora não pode acender uma luz daqui a meia hora.
                        Ok(Ordem::Fazer(p)) => avisar(descartado(p)),
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::web::testes::atender;
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Sender};

    #[test]
    fn enderecos() {
        let certo = |a: &str, b: &str, p| (a.to_string(), b.to_string(), p);
        assert_eq!(endereco("http://casa.local:8123/"), Some(certo("ws://casa.local:8123/api/websocket", "casa.local", 8123)));
        assert_eq!(endereco("https://casa.exemplo"), Some(certo("wss://casa.exemplo/api/websocket", "casa.exemplo", 443)));
        assert_eq!(endereco("http://[::1]:8123"), Some(certo("ws://[::1]:8123/api/websocket", "::1", 8123)));
        for ruim in ["", "casa.local:8123", "ftp://a", "http://", "http://a:b@c", "http://a:99999"] {
            assert_eq!(endereco(ruim), None, "{ruim}");
        }
    }

    /// Um Home Assistant de mentira, que atende uma conexão de cada vez. Os tokens que valem começam com `certo`.
    fn servidor(vezes: usize) -> (String, Receiver<Value>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let (diz, ouve) = channel();
        std::thread::spawn(move || {
            for i in 0..vezes {
                let mut c = l.accept().unwrap().0;
                let mut b = [0; 4];
                c.peek(&mut b).unwrap();
                if &b == b"POST" {
                    // O segredo diz como a renovação acaba.
                    let r = |_: &str, f: &str| {
                        if f.contains("refresh_token=vencido") {
                            (400, json!({ "error": "invalid_grant" }).to_string())
                        } else {
                            (200, json!({ "access_token": if f.contains("=bom") { "certo" } else { "errado" }, "expires_in": 1800 }).to_string())
                        }
                    };
                    let _ = diz.send(json!({ "type": atender(&mut c, r).0 }));
                } else {
                    conversar(tungstenite::accept(c).unwrap(), &diz, i);
                }
            }
        });
        (url, ouve)
    }
    fn conversar(mut s: WebSocket<TcpStream>, diz: &Sender<Value>, vez: usize) {
        let mut manda = |v: Value| drop(s.send(Message::text(v.to_string())));
        manda(json!({ "type": "auth_required" }));
        while let Ok(m) = s.read() {
            let Message::Text(t) = m else { break };
            let v: Value = serde_json::from_str(&t).unwrap();
            let _ = diz.send(v.clone());
            let mut manda = |v: Value| drop(s.send(Message::text(v.to_string())));
            let certo = |r: Value| json!({ "id": v["id"], "type": "result", "success": true, "result": r });
            let evento = |n: u64, e: Value| json!({ "id": n, "type": "event", "event": e });
            let negado = |e: Value| json!({ "id": v["id"], "type": "result", "success": false, "error": e });
            match v["type"].as_str().unwrap() {
                "auth" if v["access_token"].as_str().unwrap().starts_with("certo") => manda(json!({ "type": "auth_ok" })),
                "auth" => {
                    manda(json!({ "type": "auth_invalid" }));
                    return;
                }
                // Depois dele, as mensagens podem vir juntas.
                "supported_features" => assert_eq!((v["id"].as_u64(), &v["features"]["coalesce_messages"]), (Some(1), &json!(1))),
                "subscribe_entities" => {
                    manda(json!([certo(Value::Null), evento(2, json!({ "a": { "light.a": { "s": "on", "a": { "vez": vez } } } })), evento(2, json!({ "c": { "light.a": { "+": { "s": "off" } } } }))]))
                }
                "frontend/subscribe_user_data" => manda(json!([certo(Value::Null), evento(7, json!({ "value": { "number_format": "none" } }))])),
                "subscribe_events" => manda(certo(Value::Null)),
                "config/area_registry/list" => manda(certo(json!(["c", v["id"]]))),
                "lovelace/dashboards/list" => manda(certo(json!([{ "url_path": "casa" }]))),
                "frontend/get_icons" => manda(certo(json!("tipos"))),
                "frontend/get_translations" if v["category"] == "exceptions" => manda(certo(json!({ "resources": { "component.light.exceptions.fria.message": "A lâmpada {qual} está fria" } }))),
                "frontend/get_translations" => manda(certo(json!({ "resources": { format!("component.sensor.entity_component._.state.{}", v["category"].as_str().unwrap()): "x" } }))),
                "lovelace/config" if v["url_path"] == "casa" => manda(certo(json!("painel"))),
                "ping" => manda(json!({ "id": v["id"], "type": "pong" })),
                "call_service" => match v["target"]["entity_id"].as_str().unwrap() {
                    "light.recusa" => manda(negado(json!({ "message": "Not allowed" }))),
                    "light.traduz" => manda(negado(json!({ "message": "cold", "translation_domain": "light", "translation_key": "fria", "translation_placeholders": { "qual": "da sala" } }))),
                    "light.lixo" => drop(s.send(Message::text("isto não é JSON"))),
                    // Coisas que mudam no Home Assistant enquanto se está conectado.
                    "light.comodo" => (0..5).for_each(|_| manda(evento(3, json!({ "data": { "action": "update" } })))),
                    "light.painel" => manda(evento(6, json!({ "data": { "url_path": "casa" } }))),
                    "light.troca" => manda(evento(5, json!({ "data": { "action": "update", "entity_id": "light.b", "old_entity_id": "light.a", "changes": {} } }))),
                    _ => manda(certo(Value::Null)),
                },
                _ => manda(negado(json!({ "message": "não" }))),
            }
        }
    }
    const T: Duration = Duration::from_secs(10);
    fn token(url: &str, segredo: &str) -> Option<Acesso> {
        Some(Acesso { tipo: Tipo::Token, url: url.into(), client_id: String::new(), segredo: segredo.into() })
    }
    fn login(url: &str, segredo: &str) -> Option<Acesso> {
        token(url, segredo).map(|a| Acesso { tipo: Tipo::Login, client_id: "http://127.0.0.1:5/".into(), ..a })
    }
    fn comecar(a: Option<Acesso>) -> (Sender<Ordem>, Receiver<Aviso>, std::thread::JoinHandle<()>) {
        let ((manda, ordens), (diz, avisos)) = (channel(), channel());
        (manda, avisos, std::thread::spawn(move || rodar(a, ordens, move |a| drop(diz.send(a)))))
    }
    fn situacoes(avisos: &Receiver<Aviso>, n: usize) -> Vec<Situacao> {
        std::iter::from_fn(|| avisos.recv_timeout(T).ok()).filter_map(|a| if let Aviso::Situacao(s) = a { Some(s) } else { None }).take(n).collect()
    }
    fn acender(id: &str) -> Ordem {
        Ordem::Fazer(Pedido::Ligar(id.into(), true))
    }
    fn tipos(servidor: &Receiver<Value>) -> Vec<String> {
        servidor.try_iter().map(|v| v["type"].as_str().unwrap().to_string()).collect()
    }
    /// Tudo o que chega até a conversa do começo acabar, que são os quatro lotes.
    fn abertura(avisos: &Receiver<Aviso>) -> Vec<Aviso> {
        let mut v = vec![];
        while !(v.iter().any(|a| matches!(a, Aviso::Icones(_))) && v.iter().any(|a| matches!(a, Aviso::Textos(_)))) {
            v.push(avisos.recv_timeout(T).unwrap());
        }
        v
    }
    fn a(estado: &str, vez: usize) -> Value {
        json!({ "entity_id": "light.a", "state": estado, "attributes": { "vez": vez } })
    }

    #[test]
    fn conversa_inteira() {
        let (url, servidor) = servidor(1);
        let (manda, avisos, fio) = comecar(token(&url, "certo"));
        let textos = |k: &[&str]| Aviso::Textos(Traducoes::ler(&k.iter().map(|k| json!({ "resources": { format!("component.sensor.entity_component._.state.{k}"): "x" } })).collect::<Vec<_>>()));
        let comeco = abertura(&avisos);
        assert_eq!(
            comeco[..5],
            [
                Aviso::Situacao(Situacao::Conectando),
                Aviso::Tudo(json!([a("on", 0)])),
                Aviso::Situacao(Situacao::Conectado),
                Aviso::Mudou(json!({ "entity_id": "light.a", "new_state": a("off", 0) })),
                Aviso::Formato(Formato::ler(&json!({ "number_format": "none" })))
            ]
        );
        assert!(comeco.contains(&Aviso::Fichas(Box::new([json!(["c", 8]), Value::Null, Value::Null]))), "um cadastro negado não derruba nada");
        assert!(comeco.contains(&Aviso::Icones(Box::new((vec![json!("painel"), Value::Null], json!("tipos"))))), "nem um painel negado");
        assert!(comeco.contains(&textos(&["entity_component", "entity"])));
        let mut perguntas = tipos(&servidor);
        assert_eq!(
            perguntas.drain(..8).collect::<Vec<_>>(),
            ["auth", "supported_features", "subscribe_entities", "subscribe_events", "subscribe_events", "subscribe_events", "subscribe_events", "frontend/subscribe_user_data"],
            "primeiro ouvir"
        );

        for (id, texto) in [("light.recusa", "Not allowed"), ("light.traduz", "A lâmpada da sala está fria")] {
            manda.send(acender(id)).unwrap();
            assert_eq!(avisos.recv_timeout(T).unwrap(), Aviso::Recusado(id.into(), texto.into()));
        }
        manda.send(acender("light.a")).unwrap();
        assert!(avisos.recv_timeout(Duration::from_millis(400)).is_err(), "o que dá certo se vê no estado");
        drop(manda);
        fio.join().unwrap();
    }
    #[test]
    fn cadastros_se_atualizam_sozinhos() {
        let (url, servidor) = servidor(1);
        let (manda, avisos, _fio) = comecar(token(&url, "certo"));
        abertura(&avisos);
        tipos(&servidor);
        manda.send(acender("light.comodo")).unwrap();
        let Aviso::Fichas(f) = avisos.recv_timeout(T).unwrap() else { panic!() };
        assert!(f[0][0] == "c" && f[0][1].as_u64() > Some(8));
        assert_eq!(tipos(&servidor), ["call_service", "config/area_registry/list"], "vários avisos, uma leitura, e só da lista que mudou");
        manda.send(acender("light.painel")).unwrap();
        assert!(matches!(avisos.recv_timeout(T).unwrap(), Aviso::Icones(i) if i.1 == "tipos"));
        assert_eq!(tipos(&servidor), ["call_service", "lovelace/dashboards/list", "lovelace/config", "lovelace/config"]);
        manda.send(acender("light.troca")).unwrap();
        assert_eq!(avisos.recv_timeout(T).unwrap(), Aviso::Renomeado("light.a".into(), "light.b".into()));
        assert!(matches!(avisos.recv_timeout(T).unwrap(), Aviso::Fichas(f) if f[0][0] == "c"), "as outras listas ficam");
    }
    #[test]
    fn lixo_recomeca_e_a_volta_troca_tudo() {
        let (url, _servidor) = servidor(2);
        let (manda, avisos, _fio) = comecar(token(&url, "certo"));
        abertura(&avisos);
        manda.send(acender("light.lixo")).unwrap();
        assert_eq!(avisos.recv_timeout(T).unwrap(), Aviso::Situacao(Situacao::SemConexao));
        assert_eq!(avisos.recv_timeout(T).unwrap(), Aviso::Tudo(json!([a("on", 1)])));
        assert_eq!(avisos.recv_timeout(T).unwrap(), Aviso::Situacao(Situacao::Conectado));
    }
    #[test]
    fn token_errado_nao_insiste_e_aceita_outro() {
        let (url, servidor) = servidor(2);
        let (manda, avisos, _fio) = comecar(token(&url, "errado"));
        assert_eq!(situacoes(&avisos, 2), [Situacao::Conectando, Situacao::Vencido]);
        assert!(avisos.recv_timeout(Duration::from_millis(1500)).is_err());
        assert_eq!(servidor.try_iter().count(), 1);
        manda.send(Ordem::Acesso(token(&url, "certo"))).unwrap();
        assert_eq!(situacoes(&avisos, 2), [Situacao::Conectando, Situacao::Conectado]);
    }
    #[test]
    fn o_login_se_renova() {
        // Um segredo bom, um que renova mas não entra e um vencido.
        for (segredo, vezes, sai, perguntas) in [
            ("bom", 2, Situacao::Conectado, vec!["POST /auth/token", "auth"]),
            ("ruim", 4, Situacao::Vencido, vec!["POST /auth/token", "auth", "POST /auth/token", "auth"]),
            ("vencido", 1, Situacao::Vencido, vec!["POST /auth/token"]),
        ] {
            let (url, servidor) = servidor(vezes);
            let (_manda, avisos, _fio) = comecar(login(&url, segredo));
            let s = situacoes(&avisos, 2 + (segredo == "ruim") as usize);
            assert_eq!(s.last(), Some(&sai), "{segredo}");
            assert_eq!(tipos(&servidor)[..perguntas.len()], perguntas, "{segredo}");
        }
    }
    #[test]
    fn sair_esquece_o_acesso() {
        let (url, servidor) = servidor(3);
        let (manda, avisos, _fio) = comecar(token(&url, "certo"));
        abertura(&avisos);
        manda.send(Ordem::Acesso(None)).unwrap();
        manda.send(acender("light.a")).unwrap();
        assert!(matches!(avisos.recv_timeout(T).unwrap(), Aviso::Recusado(..)));
        tipos(&servidor);
        assert!(avisos.recv_timeout(Duration::from_millis(1200)).is_err() && tipos(&servidor).is_empty());
    }
    #[test]
    fn sem_servidor_avisa_e_recusa_cliques() {
        let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        for a in [token, login] {
            let (manda, avisos, _fio) = comecar(a(&format!("http://127.0.0.1:{porta}"), "x"));
            assert_eq!(situacoes(&avisos, 2), [Situacao::Conectando, Situacao::SemConexao], "sem rede o acesso não vence");
            manda.send(acender("light.a")).unwrap();
            let ate = Instant::now() + T;
            while !matches!(avisos.recv_timeout(T).unwrap(), Aviso::Recusado(id, _) if id == "light.a") {
                assert!(Instant::now() < ate);
            }
        }
    }
    #[test]
    fn insiste_logo_e_depois_devagar() {
        let s = Duration::from_secs;
        assert_eq!([0, 1, 2, 5, 9].map(|n| espera(n, s(20)).as_secs()), [0, 1, 2, 5, 5]);
        assert_eq!([61, 120, 180, 9000].map(|f| espera(9, s(f)).as_secs()), [10, 20, 30, 30]);
    }
    #[test]
    fn acordar_confere_a_conexao() {
        let (url, servidor) = servidor(1);
        let (manda, avisos, _fio) = comecar(token(&url, "certo"));
        abertura(&avisos);
        tipos(&servidor);
        manda.send(Ordem::Acordou).unwrap();
        assert!(avisos.recv_timeout(RESPOSTA + Duration::from_secs(1)).is_err(), "respondeu, então nada muda");
        assert_eq!(tipos(&servidor), ["ping"]);
    }
}
