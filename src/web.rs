//! Pedidos HTTP curtos pelo próprio Windows, que confere os certificados. Nenhum redirecionamento é seguido: um token só vai para onde foi mandado.
use std::ffi::c_void;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Partes {
    pub seguro: bool,
    /// Sem os colchetes de um IPv6.
    pub host: String,
    pub porta: u16,
    /// O que vem depois do host, sem a barra do fim; quase sempre vazio.
    pub caminho: String,
}
/// Separa um endereço `http` ou `https`. Um com usuário e senha não serve.
pub fn partes(url: &str) -> Option<Partes> {
    let url = url.trim().trim_end_matches('/');
    let (seguro, resto) = match url.split_once("://")? {
        ("http", r) => (false, r),
        ("https", r) => (true, r),
        _ => return None,
    };
    let (autoridade, caminho) = resto.find('/').map_or((resto, ""), |i| resto.split_at(i));
    if autoridade.contains(['@', '?', '#', '\\']) || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (host, porta) = match autoridade.rsplit_once(':') {
        Some((h, p)) if !p.contains(']') => (h, p.parse().ok().filter(|p| *p > 0)?),
        _ => (autoridade, if seguro { 443 } else { 80 }),
    };
    let host = host.trim_matches(['[', ']']);
    (!host.is_empty()).then(|| Partes { seguro, host: host.into(), porta, caminho: caminho.into() })
}
/// O endereço de uma casa como se digita ou se copia do navegador: sem `http://`, ou com uma página no fim.
pub fn arrumar(texto: &str) -> Option<String> {
    let texto = texto.trim();
    let url = if texto.contains("://") { texto.to_string() } else { format!("http://{texto}") };
    let (esquema, resto) = url.split_once("://")?;
    let autoridade = resto.split(['/', '?', '#']).next()?;
    let url = format!("{}://{autoridade}", esquema.to_ascii_lowercase());
    partes(&url).map(|_| url)
}
/// Se dois endereços são da mesma casa.
pub fn mesma(a: &str, b: &str) -> bool {
    matches!((partes(a), partes(b)), (Some(a), Some(b)) if (a.seguro, a.porta, a.host.to_ascii_lowercase()) == (b.seguro, b.porta, b.host.to_ascii_lowercase()))
}

pub fn escapar(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
pub fn soltar(s: &str) -> String {
    let b = s.as_bytes();
    let (mut v, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        v.push(hex.unwrap_or(if b[i] == b'+' { b' ' } else { b[i] }));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&v).into_owned()
}
/// Campos de um formulário, ou de um endereço depois do `?`.
pub fn campos(v: &[(&str, &str)]) -> String {
    v.iter().map(|(k, x)| format!("{k}={}", escapar(x))).collect::<Vec<_>>().join("&")
}

pub struct Resposta {
    pub status: u16,
    pub corpo: String,
}
/// Fecha o que o Windows abriu, na ordem contrária.
struct Aberto(*mut c_void);
impl Aberto {
    fn novo(p: *mut c_void) -> Option<Self> {
        (!p.is_null()).then_some(Self(p))
    }
}
impl Drop for Aberto {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}
/// Uma resposta maior que isto não é do que se pergunta aqui.
const LIMITE: usize = 1 << 20;

/// Com `formulario` é um POST; sem ele, um GET. `None` quando não houve resposta.
pub fn pedir(url: &str, formulario: Option<&str>) -> Option<Resposta> {
    let p = partes(url)?;
    // O Windows quer os colchetes de volta.
    let host = HSTRING::from(if p.host.contains(':') { format!("[{}]", p.host) } else { p.host });
    let caminho = HSTRING::from(if p.caminho.is_empty() { "/" } else { p.caminho.as_str() });
    unsafe {
        let sessao = Aberto::novo(WinHttpOpen(w!("CasaPill"), WINHTTP_ACCESS_TYPE_NO_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(sessao.0, 4000, 4000, 6000, 6000).ok()?;
        let casa = Aberto::novo(WinHttpConnect(sessao.0, &host, p.porta, 0))?;
        let verbo = if formulario.is_some() { w!("POST") } else { w!("GET") };
        let pedido =
            Aberto::novo(WinHttpOpenRequest(casa.0, verbo, &caminho, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if p.seguro { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
        let sem = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        WinHttpSetOption(Some(pedido.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&sem.to_ne_bytes())).ok()?;
        let tipo: Vec<u16> = "Content-Type: application/x-www-form-urlencoded".encode_utf16().collect();
        let corpo = formulario.unwrap_or("").as_bytes();
        WinHttpSendRequest(pedido.0, formulario.map(|_| tipo.as_slice()), (!corpo.is_empty()).then_some(corpo.as_ptr() as _), corpo.len() as u32, corpo.len() as u32, 0).ok()?;
        WinHttpReceiveResponse(pedido.0, std::ptr::null_mut()).ok()?;
        let (mut status, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(pedido.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut status as *mut _ as _), &mut n, std::ptr::null_mut()).ok()?;
        let (mut tudo, mut bloco) = (vec![], [0u8; 4096]);
        loop {
            let mut n = 0;
            WinHttpReadData(pedido.0, bloco.as_mut_ptr() as _, bloco.len() as u32, &mut n).ok()?;
            if n == 0 {
                break;
            }
            tudo.extend_from_slice(&bloco[..n as usize]);
            if tudo.len() > LIMITE {
                return None;
            }
        }
        Some(Resposta { status: status as u16, corpo: String::from_utf8(tudo).ok()? })
    }
}

#[cfg(test)]
pub mod testes {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Receiver};

    /// O que um servidor de mentira recebeu: `POST /auth/token` e o formulário.
    pub fn atender(s: &mut std::net::TcpStream, responder: impl Fn(&str, &str) -> (u16, String)) -> (String, String) {
        let mut l = BufReader::new(s.try_clone().unwrap());
        let (mut primeira, mut tamanho) = (String::new(), 0);
        l.read_line(&mut primeira).unwrap();
        loop {
            let mut linha = String::new();
            l.read_line(&mut linha).unwrap();
            if linha.trim().is_empty() {
                break;
            }
            if let Some(n) = linha.to_ascii_lowercase().strip_prefix("content-length:") {
                tamanho = n.trim().parse().unwrap();
            }
        }
        let mut corpo = vec![0; tamanho];
        l.read_exact(&mut corpo).unwrap();
        let (qual, corpo) = (primeira.rsplit_once(' ').unwrap().0.to_string(), String::from_utf8(corpo).unwrap());
        let (status, r) = responder(&qual, &corpo);
        let extra = if status == 302 { "Location: /outro\r\n" } else { "" };
        write!(s, "HTTP/1.1 {status} X\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{r}", r.len()).unwrap();
        (qual, corpo)
    }
    /// Atende `vezes` pedidos em `ip` e conta o que recebeu.
    pub fn servidor(ip: &str, vezes: usize, responder: impl Fn(&str, &str) -> (u16, String) + Send + 'static) -> (String, Receiver<(String, String)>) {
        let l = TcpListener::bind((ip, 0)).unwrap();
        let porta = l.local_addr().unwrap().port();
        let (diz, ouve) = channel();
        std::thread::spawn(move || {
            for _ in 0..vezes {
                let _ = diz.send(atender(&mut l.accept().unwrap().0, &responder));
            }
        });
        (if ip.contains(':') { format!("http://[{ip}]:{porta}") } else { format!("http://{ip}:{porta}") }, ouve)
    }

    #[test]
    fn enderecos_digitados() {
        for (digitado, sai) in [
            ("casa.local:8123", Some("http://casa.local:8123")),
            (" HTTP://casa:8123/lovelace/0?x=1 ", Some("http://casa:8123")),
            ("https://casa.exemplo/", Some("https://casa.exemplo")),
            ("[::1]:8123", Some("http://[::1]:8123")),
            ("http://eu:senha@casa", None),
            ("eu@casa", None),
            ("ftp://casa", None),
            ("casa nova", None),
            ("", None),
            ("casa:porta", None),
            ("casa:0", None),
        ] {
            assert_eq!(arrumar(digitado).as_deref(), sai, "{digitado}");
        }
        assert!(mesma("http://Casa:8123/", "http://casa:8123") && mesma("https://casa", "https://casa:443"));
        assert!(!mesma("http://casa:8123", "https://casa:8123") && !mesma("http://casa", "http://outra") && !mesma("", ""));
    }
    #[test]
    fn campos_vao_e_voltam() {
        let c = campos(&[("a", "http://127.0.0.1:1/"), ("b", "ç &=+")]);
        assert_eq!(c, "a=http%3A%2F%2F127.0.0.1%3A1%2F&b=%C3%A7%20%26%3D%2B");
        assert_eq!(soltar("%C3%A7%20%26%3D%2B"), "ç &=+");
        assert_eq!(soltar("a+b%2"), "a b%2");
    }
    #[test]
    fn pergunta_manda_e_nao_segue_desvios() {
        for ip in ["127.0.0.1", "::1"] {
            let (url, recebeu) = servidor(ip, 3, |q, c| if q == "GET /desvio" { (302, String::new()) } else { (if c.is_empty() { 200 } else { 403 }, format!("olá {c}")) });
            let r = pedir(&url, None).unwrap();
            assert_eq!((r.status, r.corpo.as_str()), (200, "olá "));
            let r = pedir(&format!("{url}/auth/token"), Some("a=1&b=2")).unwrap();
            assert_eq!((r.status, r.corpo.as_str()), (403, "olá a=1&b=2"));
            assert_eq!(pedir(&format!("{url}/desvio"), None).unwrap().status, 302);
            assert_eq!(recebeu.iter().map(|r| r.0).collect::<Vec<_>>(), ["GET /", "POST /auth/token", "GET /desvio"]);
        }
        let fechada = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(pedir(&format!("http://{fechada}"), None).is_none());
    }
}
