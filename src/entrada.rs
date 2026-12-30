//! Entrar pelo navegador, como a documentação do Home Assistant pede a um programa: OAuth 2 com PKCE e volta para uma porta deste computador.
use crate::cofre::{Acesso, Tipo};
use crate::textos::{idioma, T};
use crate::web::{campos, pedir, soltar};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::*;

/// Por que não deu para entrar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recusa {
    Cancelado,
    SemRede,
    /// Antes da versão 2026.10.
    SemPkce,
    Demorou,
    Negado,
}
/// Por que um acesso não foi renovado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falha {
    /// O Home Assistant respondeu que este acesso não vale mais.
    Negado,
    /// Nada se sabe do acesso: ele não pode ser apagado por isto.
    Rede,
}
/// O token de acesso, que dura meia hora e só existe na memória.
pub struct Passe {
    pub token: String,
    pub vence: Instant,
}

/// Quanto se espera pela pessoa no navegador.
const PRAZO: Duration = Duration::from_secs(300);

fn base64(b: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..=c.len()).for_each(|i| s.push(L[(n >> (18 - 6 * i) & 63) as usize] as char));
    }
    s
}
/// 256 bits que ninguém adivinha.
fn sorteio() -> Option<String> {
    let mut b = [0u8; 32];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then(|| base64(&b))
}
fn desafio(verificador: &str) -> Option<String> {
    let mut b = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, verificador.as_bytes(), &mut b) }.is_ok().then(|| base64(&b))
}
fn em(url: &str, caminho: &str) -> String {
    format!("{}{caminho}", url.trim_end_matches('/'))
}

/// Espera a pessoa entrar pelo navegador, que `abrir` põe na página certa.
pub fn entrar(url: &str, parar: &AtomicBool, abrir: impl Fn(&str)) -> Result<Acesso, Recusa> {
    entrar_em(url, parar, abrir, PRAZO)
}
fn entrar_em(url: &str, parar: &AtomicBool, abrir: impl Fn(&str), prazo: Duration) -> Result<Acesso, Recusa> {
    let r = pedir(&em(url, "/.well-known/oauth-authorization-server"), None).filter(|r| r.status < 500).ok_or(Recusa::SemRede)?;
    let sabe: Value = serde_json::from_str(&r.corpo).unwrap_or_default();
    if r.status != 200 || !sabe["code_challenge_methods_supported"].as_array().is_some_and(|m| m.iter().any(|x| x == "S256")) {
        return Err(Recusa::SemPkce);
    }
    let porta = TcpListener::bind("127.0.0.1:0").and_then(|l| l.set_nonblocking(true).map(|_| l)).map_err(|_| Recusa::SemRede)?;
    let aqui = format!("127.0.0.1:{}", porta.local_addr().map_err(|_| Recusa::SemRede)?.port());
    let client_id = format!("http://{aqui}/");
    let (estado, verificador) = (sorteio().ok_or(Recusa::SemRede)?, sorteio().ok_or(Recusa::SemRede)?);
    let desafio = desafio(&verificador).ok_or(Recusa::SemRede)?;
    if parar.load(Ordering::Relaxed) {
        return Err(Recusa::Cancelado);
    }
    abrir(&format!(
        "{}?{}",
        em(url, "/auth/authorize"),
        campos(&[("response_type", "code"), ("client_id", &client_id), ("redirect_uri", &client_id), ("state", &estado), ("code_challenge", &desafio), ("code_challenge_method", "S256")])
    ));
    let ate = Instant::now() + prazo;
    loop {
        if parar.load(Ordering::Relaxed) {
            return Err(Recusa::Cancelado);
        }
        if Instant::now() > ate {
            return Err(Recusa::Demorou);
        }
        let Ok((mut s, _)) = porta.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        match volta(&mut s, &aqui, &estado) {
            // O navegador também pede o ícone da página, ou abre uma conexão à toa.
            Volta::Outra => {}
            Volta::Negada => {
                pagina(&mut s, 200, T::PaginaNegada.s(), T::PaginaVolte.s());
                return Err(Recusa::Negado);
            }
            Volta::Codigo(codigo) => {
                let r = trocar(url, &client_id, &codigo, &verificador);
                match r {
                    Ok(_) => pagina(&mut s, 200, T::PaginaPronto.s(), T::PaginaConectada.s()),
                    Err(_) => pagina(&mut s, 200, T::PaginaErro.s(), T::PaginaVolte.s()),
                }
                return r;
            }
        }
    }
}
fn trocar(url: &str, client_id: &str, codigo: &str, verificador: &str) -> Result<Acesso, Recusa> {
    let c = campos(&[("grant_type", "authorization_code"), ("code", codigo), ("client_id", client_id), ("code_verifier", verificador)]);
    let r = pedir(&em(url, "/auth/token"), Some(&c)).filter(|r| r.status < 500).ok_or(Recusa::SemRede)?;
    let v: Value = serde_json::from_str(&r.corpo).unwrap_or_default();
    let segredo = v["refresh_token"].as_str().filter(|t| r.status == 200 && !t.is_empty()).ok_or(Recusa::Negado)?;
    Ok(Acesso { tipo: Tipo::Login, url: url.into(), client_id: client_id.into(), segredo: segredo.into() })
}

enum Volta {
    Codigo(String),
    Negada,
    Outra,
}
/// O que o navegador trouxe. Só vale o que tem o `state` deste login.
fn volta(s: &mut TcpStream, aqui: &str, estado: &str) -> Volta {
    let _ = s.set_nonblocking(false);
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    let (mut lido, mut bloco) = (vec![], [0u8; 2048]);
    while !lido.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut bloco) {
            Ok(n) if n > 0 && lido.len() < 16_384 => lido.extend_from_slice(&bloco[..n]),
            _ => return Volta::Outra,
        }
    }
    let texto = String::from_utf8_lossy(&lido);
    let mut linhas = texto.split("\r\n");
    let alvo = linhas.next().and_then(|l| l.strip_prefix("GET ")).and_then(|l| l.split(' ').next()).unwrap_or("");
    let daqui = linhas.any(|l| l.split_once(':').is_some_and(|(k, v)| k.eq_ignore_ascii_case("host") && v.trim() == aqui));
    let Some(q) = alvo.strip_prefix("/?").filter(|_| daqui) else {
        pagina(s, 404, T::PaginaNada.s(), "");
        return Volta::Outra;
    };
    let campo = |k: &str| q.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| soltar(p.1));
    if campo("state").as_deref() != Some(estado) {
        pagina(s, 400, T::PaginaOutra.s(), T::PaginaRetome.s());
        return Volta::Outra;
    }
    campo("code").filter(|c| !c.is_empty()).map_or(Volta::Negada, Volta::Codigo)
}
fn pagina(s: &mut TcpStream, status: u16, titulo: &str, texto: &str) {
    let corpo = format!("<!doctype html><html lang=\"{}\"><meta charset=\"utf-8\"><title>Casa Pill</title><style>:root{{color-scheme:light dark}}body{{font:16px system-ui;display:grid;place-content:center;min-height:90vh;text-align:center}}</style><h1>{titulo}</h1><p>{texto}</p></html>", idioma().codigo());
    let _ = write!(
        s,
        "HTTP/1.1 {status} OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{corpo}",
        corpo.len()
    );
}

/// Um token de acesso novo.
pub fn renovar(a: &Acesso) -> Result<Passe, Falha> {
    let c = campos(&[("grant_type", "refresh_token"), ("refresh_token", &a.segredo), ("client_id", &a.client_id)]);
    let r = pedir(&em(&a.url, "/auth/token"), Some(&c)).ok_or(Falha::Rede)?;
    let v: Value = serde_json::from_str(&r.corpo).unwrap_or_default();
    match (r.status, v["access_token"].as_str()) {
        (200, Some(t)) => Ok(Passe { token: t.into(), vence: Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(1800).min(86_400)) }),
        // Um endereço bloqueado também recebe 403, mas sem dizer nada do acesso.
        (400 | 403, _) if v["error"].is_string() => Err(Falha::Negado),
        _ => Err(Falha::Rede),
    }
}
/// Cancela o acesso no Home Assistant. Diz se ele respondeu.
pub fn revogar(a: &Acesso) -> bool {
    a.tipo == Tipo::Login && pedir(&em(&a.url, "/auth/revoke"), Some(&campos(&[("token", &a.segredo)]))).is_some_and(|r| r.status == 200)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::web::testes::servidor;
    use std::sync::Arc;

    #[test]
    fn o_desafio_e_o_da_norma() {
        assert_eq!(desafio("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap(), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        let (a, b) = (sorteio().unwrap(), sorteio().unwrap());
        assert!(a.len() == 43 && a != b && a.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)));
        assert_eq!((base64(b"a"), base64(b"ab"), base64(b"abc")), ("YQ".into(), "YWI".into(), "YWJj".into()));
    }

    const SABE: &str = r#"{"code_challenge_methods_supported":["S256"]}"#;
    fn casa(troca: (u16, &'static str)) -> (String, std::sync::mpsc::Receiver<(String, String)>) {
        servidor("127.0.0.1", 2, move |q, _| if q.starts_with("GET /.well-known/") { (200, SABE.into()) } else { (troca.0, troca.1.into()) })
    }
    fn campo(url: &str, k: &str) -> String {
        url.split(['?', '&']).filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| soltar(p.1)).unwrap()
    }
    /// O navegador chama a volta com cada um destes finais, nesta ordem.
    fn navegador(url: &str, finais: &[&str]) -> Vec<u16> {
        let (volta, estado) = (campo(url, "redirect_uri"), campo(url, "state"));
        finais.iter().map(|f| pedir(&format!("{volta}{}", f.replace("ESTADO", &estado)), None).unwrap().status).collect()
    }
    #[test]
    fn login_completo() {
        let (url, recebeu) = casa((200, r#"{"access_token":"curto","refresh_token":"longo","expires_in":1800}"#));
        let (diz, ouve) = std::sync::mpsc::channel();
        let a = entrar(&url, &AtomicBool::new(false), move |u| {
            let (u, diz) = (u.to_string(), diz.clone());
            std::thread::spawn(move || {
                let r = navegador(&u, &["favicon.ico", "?code=abc&state=errado", "?code=a%2Fbc&state=ESTADO"]);
                drop(diz.send((u, r)));
            });
        })
        .unwrap();
        let (pagina, respostas) = ouve.recv().unwrap();
        assert_eq!(respostas, [404, 400, 200]);
        assert!(pagina.starts_with(&format!("{url}/auth/authorize?response_type=code&")));
        let volta = campo(&pagina, "redirect_uri");
        assert!(volta.starts_with("http://127.0.0.1:") && volta.ends_with('/'));
        assert_eq!((campo(&pagina, "client_id"), campo(&pagina, "code_challenge_method")), (volta.clone(), "S256".into()));
        assert_eq!(a, Acesso { tipo: Tipo::Login, url, client_id: volta.clone(), segredo: "longo".into() });
        let troca = recebeu.iter().nth(1).unwrap();
        let c = |k| campo(&format!("?{}", troca.1), k);
        assert_eq!((troca.0.as_str(), c("grant_type"), c("code"), c("client_id")), ("POST /auth/token", "authorization_code".into(), "a/bc".into(), volta));
        assert_eq!(desafio(&c("code_verifier")).unwrap(), campo(&pagina, "code_challenge"), "o verificador é o do desafio");
    }
    #[test]
    fn login_que_nao_termina() {
        let nunca = AtomicBool::new(false);
        let com = |finais: &'static [&'static str]| {
            move |u: &str| {
                let u = u.to_string();
                std::thread::spawn(move || navegador(&u, finais));
            }
        };
        let (url, _r) = casa((400, r#"{"error":"invalid_request"}"#));
        assert_eq!(entrar(&url, &nunca, com(&["?code=velho&state=ESTADO"])), Err(Recusa::Negado));
        let (url, _r) = casa((200, "{}"));
        assert_eq!(entrar(&url, &nunca, com(&["?error=access_denied&state=ESTADO"])), Err(Recusa::Negado));
        let (url, _r) = casa((200, "{}"));
        assert_eq!(entrar_em(&url, &nunca, |_| {}, Duration::from_millis(300)), Err(Recusa::Demorou));
        let (url, _r) = casa((200, "{}"));
        let parar = Arc::new(AtomicBool::new(false));
        let p = parar.clone();
        assert_eq!(entrar(&url, &parar, move |_| p.store(true, Ordering::Relaxed)), Err(Recusa::Cancelado));
        for (status, corpo) in [(404, "404: Not Found"), (200, r#"{"response_types_supported":["code"]}"#), (200, "<html>")] {
            let (url, _r) = servidor("127.0.0.1", 1, move |_, _| (status, corpo.into()));
            assert_eq!(entrar(&url, &nunca, |_| panic!("não abre o navegador")), Err(Recusa::SemPkce));
        }
        let (url, _r) = servidor("127.0.0.1", 1, |_, _| (502, String::new()));
        assert_eq!(entrar(&url, &nunca, |_| {}), Err(Recusa::SemRede));
    }
    #[test]
    fn so_uma_recusa_de_verdade_condena_o_acesso() {
        let a = |url| Acesso { tipo: Tipo::Login, url, client_id: "http://127.0.0.1:5/".into(), segredo: "longo".into() };
        for (status, corpo, falha) in [
            (400, r#"{"error":"invalid_grant"}"#, Falha::Negado),
            (403, r#"{"error":"access_denied"}"#, Falha::Negado),
            (403, "403: Forbidden", Falha::Rede),
            (500, r#"{"error":"x"}"#, Falha::Rede),
            (200, "{}", Falha::Rede),
            (302, "", Falha::Rede),
        ] {
            let (url, _r) = servidor("127.0.0.1", 1, move |_, _| (status, corpo.into()));
            assert_eq!(renovar(&a(url)).err(), Some(falha), "{status} {corpo}");
        }
        let fechada = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert_eq!(renovar(&a(format!("http://{fechada}"))).err(), Some(Falha::Rede));
        let (url, recebeu) = servidor("127.0.0.1", 2, |q, _| if q == "POST /auth/revoke" { (200, String::new()) } else { (200, r#"{"access_token":"novo","expires_in":1800}"#.into()) });
        let p = renovar(&a(url.clone())).unwrap();
        assert!(p.token == "novo" && p.vence > Instant::now() + Duration::from_secs(1700));
        assert!(revogar(&a(url.clone())));
        assert!(!revogar(&Acesso { tipo: Tipo::Token, ..a(url) }), "um token de longa duração não se cancela assim");
        let recebeu: Vec<_> = recebeu.iter().collect();
        assert_eq!(recebeu[0].1, "grant_type=refresh_token&refresh_token=longo&client_id=http%3A%2F%2F127.0.0.1%3A5%2F");
        assert_eq!(recebeu[1], ("POST /auth/revoke".into(), "token=longo".into()));
    }
    /// Entra e sai de uma casa de verdade, sem acionar nada; alguém precisa abrir a página que ele escreve em `CASA_PAGINA`.
    /// `CASA_URL=… CASA_PAGINA=… cargo test -- --ignored casa_de_verdade --nocapture`
    #[test]
    #[ignore]
    fn casa_de_verdade() {
        use crate::rede::{rodar, Aviso, Ordem, Situacao};
        let (url, pagina) = (std::env::var("CASA_URL").unwrap(), std::env::var("CASA_PAGINA").unwrap());
        let a = entrar_em(&url, &AtomicBool::new(false), |u| std::fs::write(&pagina, u).unwrap(), Duration::from_secs(240)).unwrap();
        println!("entrou: {:?}, sem mostrar o segredo", a.tipo);
        assert!(renovar(&a).is_ok());
        let (diz, ouve) = std::sync::mpsc::channel();
        let (ordens, pedidos) = std::sync::mpsc::channel();
        let b = a.clone();
        std::thread::spawn(move || rodar(Some(b), pedidos, move |x| drop(diz.send(x))));
        let fim = Instant::now() + Duration::from_secs(15);
        let (mut ligou, mut itens, mut fichas) = (false, 0, false);
        while !(ligou && itens > 0 && fichas) {
            match ouve.recv_timeout(fim.saturating_duration_since(Instant::now())).expect("a casa não respondeu") {
                Aviso::Situacao(s) => ligou = s == Situacao::Conectado,
                Aviso::Tudo(v) => itens = v.as_array().map_or(0, Vec::len),
                Aviso::Fichas(_) => fichas = true,
                _ => {}
            }
        }
        println!("conectou: {itens} itens");
        assert!(revogar(&a), "o acesso se cancela");
        assert_eq!(renovar(&a).err(), Some(Falha::Negado), "cancelado não renova");
        // Quem estava conectado descobre que o acesso acabou.
        let fim = Instant::now() + Duration::from_secs(30);
        while ouve.recv_timeout(fim.saturating_duration_since(Instant::now())).expect("não percebeu que o acesso acabou") != Aviso::Situacao(Situacao::Vencido) {}
        println!("acesso cancelado e percebido");
        drop(ordens.send(Ordem::Acesso(None)));
    }
}
