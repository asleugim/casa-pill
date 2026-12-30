//! As casas que se anunciam na rede local. Qualquer aparelho pode dizer que é uma: aqui só se faz a lista, e nada se conecta.
use crate::web::arrumar;
use std::ffi::c_void;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::{w, PWSTR};
use windows::Win32::Foundation::DNS_REQUEST_PENDING;
use windows::Win32::NetworkManagement::Dns::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Achada {
    pub nome: String,
    pub url: String,
    /// Diz que dois anúncios são da mesma casa; pode ser vazio.
    pub uuid: String,
}
/// Um anúncio como veio: o nome do serviço, o endereço, a porta e os campos.
struct Anuncio {
    servico: String,
    ip: Option<Ipv4Addr>,
    porta: u16,
    campos: Vec<(String, String)>,
}
/// `None` para o que ainda está sendo instalado ou não diz onde fica.
fn achada(a: Anuncio) -> Option<Achada> {
    let campo = |k: &str| a.campos.iter().find(|c| c.0.eq_ignore_ascii_case(k)).map(|c| c.1.trim());
    if campo("landingpage").is_some() {
        return None;
    }
    let url = campo("internal_url").and_then(arrumar).or_else(|| Some(format!("http://{}:{}", a.ip?, a.porta)))?;
    let nome = campo("location_name").filter(|n| !n.is_empty()).or(a.servico.split("._home-assistant").next()).unwrap_or_default();
    let nome: String = nome.chars().filter(|c| !c.is_control()).take(60).collect();
    Some(Achada { nome: if nome.is_empty() { "Home Assistant".into() } else { nome }, url, uuid: campo("uuid").unwrap_or_default().into() })
}
/// Junta uma casa à lista. Diz se algo mudou.
pub fn juntar(lista: &mut Vec<Achada>, nova: Achada) -> bool {
    let mesma = |a: &Achada| crate::web::mesma(&a.url, &nova.url) || !nova.uuid.is_empty() && a.uuid == nova.uuid;
    match lista.iter().position(mesma) {
        Some(i) if lista[i] == nova => return false,
        Some(i) => lista[i] = nova,
        // Uma rede não tem tantas; mais que isto é alguém brincando.
        None if lista.len() >= 16 => return false,
        None => lista.push(nova),
    }
    true
}

/// Para onde vão as respostas do Windows, que podem chegar até depois do fim da procura.
static CANAL: Mutex<Option<Sender<Anuncio>>> = Mutex::new(None);

/// Uma resposta traz junto tudo o que se precisa: o nome, a porta, o endereço e os campos.
unsafe extern "system" fn ao_achar(_: u32, _: *const c_void, registros: *const DNS_RECORDW) {
    let texto = |p: PWSTR| if p.is_null() { String::new() } else { unsafe { p.to_string() }.unwrap_or_default() };
    let mut a = Anuncio { servico: String::new(), ip: None, porta: 0, campos: vec![] };
    unsafe {
        let mut r = registros;
        while let Some(x) = r.as_ref() {
            r = x.pNext;
            // Um prazo zerado é uma despedida.
            if x.dwTtl == 0 {
                continue;
            }
            match DNS_TYPE(x.wType) {
                DNS_TYPE_PTR => a.servico = texto(x.Data.PTR.pNameHost),
                DNS_TYPE_SRV => a.porta = x.Data.SRV.wPort,
                DNS_TYPE_A => a.ip = a.ip.or(Some(Ipv4Addr::from(x.Data.A.IpAddress.to_ne_bytes()))),
                DNS_TYPE_TEXT => {
                    let t = &x.Data.TXT;
                    let linhas = std::slice::from_raw_parts(t.pStringArray.as_ptr(), t.dwStringCount as usize);
                    a.campos.extend(linhas.iter().filter_map(|p| texto(*p).split_once('=').map(|(k, v)| (k.to_string(), v.to_string()))));
                }
                _ => {}
            }
        }
        if !registros.is_null() {
            DnsFree(Some(registros as _), DnsFreeRecordList);
        }
    }
    if a.porta == 0 {
        return;
    }
    if let Some(c) = CANAL.lock().ok().and_then(|c| c.clone()) {
        let _ = c.send(a);
    }
}

/// Procura até `parar`.
pub fn procurar(parar: Arc<AtomicBool>, achou: impl Fn(Achada)) {
    let (diz, ouve) = channel();
    if let Ok(mut c) = CANAL.lock() {
        *c = Some(diz);
    }
    let pedido = DNS_SERVICE_BROWSE_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1.0,
        InterfaceIndex: 0,
        QueryName: w!("_home-assistant._tcp.local"),
        Anonymous: DNS_SERVICE_BROWSE_REQUEST_0 { pBrowseCallback: Some(ao_achar) },
        pQueryContext: std::ptr::null_mut(),
    };
    let mut cancelar = DNS_SERVICE_CANCEL::default();
    if unsafe { DnsServiceBrowse(&pedido, &mut cancelar) } != DNS_REQUEST_PENDING {
        return;
    }
    while !parar.load(Ordering::Relaxed) {
        match ouve.recv_timeout(Duration::from_millis(200)) {
            Ok(a) => drop(achada(a).map(&achou)),
            Err(RecvTimeoutError::Timeout) => {}
            // Outra procura começou.
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    unsafe { DnsServiceBrowseCancel(&cancelar) };
}

#[cfg(test)]
mod testes {
    use super::*;

    fn anuncio(campos: &[(&str, &str)]) -> Anuncio {
        Anuncio {
            servico: "Casa da praia._home-assistant._tcp.local".into(),
            ip: Some(Ipv4Addr::new(192, 0, 2, 5)),
            porta: 8123,
            campos: campos.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        }
    }
    #[test]
    fn anuncios() {
        let a = achada(anuncio(&[("location_name", "Casa"), ("internal_url", "http://casa.local:8123"), ("uuid", "u1"), ("version", "2026.12.4")])).unwrap();
        assert_eq!(a, Achada { nome: "Casa".into(), url: "http://casa.local:8123".into(), uuid: "u1".into() });
        let a = achada(anuncio(&[("location_name", ""), ("internal_url", "")])).unwrap();
        assert_eq!((a.nome.as_str(), a.url.as_str()), ("Casa da praia", "http://192.0.2.5:8123"));
        assert_eq!(achada(anuncio(&[("internal_url", "http://eu:senha@casa")])).unwrap().url, "http://192.0.2.5:8123");
        assert!(achada(anuncio(&[("landingpage", "True")])).is_none());
        assert!(achada(Anuncio { ip: None, ..anuncio(&[]) }).is_none());
        assert_eq!(achada(anuncio(&[("location_name", &format!("a\n{}", "b".repeat(200)))])).unwrap().nome.len(), 60);
    }
    #[test]
    fn a_mesma_casa_aparece_uma_vez() {
        let a = |nome: &str, url: &str, uuid: &str| Achada { nome: nome.into(), url: url.into(), uuid: uuid.into() };
        let mut l = vec![];
        assert!(juntar(&mut l, a("Sua casa", "http://casa:8123", "")));
        assert!(juntar(&mut l, a("Casa", "http://CASA:8123/", "u1")), "agora se sabe o nome");
        assert!(!juntar(&mut l, a("Casa", "http://CASA:8123/", "u1")));
        assert!(juntar(&mut l, a("Casa", "http://192.0.2.5:8123", "u1")));
        assert!(juntar(&mut l, a("Praia", "http://praia:8123", "")));
        assert_eq!(l.iter().map(|a| a.nome.as_str()).collect::<Vec<_>>(), ["Casa", "Praia"]);
        for i in 0..99 {
            juntar(&mut l, a("x", &format!("http://x{i}"), ""));
        }
        assert_eq!(l.len(), 16);
    }
    /// Só escuta a rede de verdade: `cargo test -- --ignored anuncios_de_verdade --nocapture`.
    #[test]
    #[ignore]
    fn anuncios_de_verdade() {
        let parar = Arc::new(AtomicBool::new(false));
        let p = parar.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(4));
            p.store(true, Ordering::Relaxed);
        });
        let n = std::cell::Cell::new(0);
        procurar(parar, |a| {
            n.set(n.get() + 1);
            println!("{a:?}");
        });
        assert!(n.get() > 0, "nenhuma casa se anunciou");
    }
}
