//! Números, durações, datas e textos escritos como no painel do Home Assistant, conforme o perfil de quem usa.
use crate::textos::{idioma, Idioma};
use serde_json::Value;
use std::collections::HashMap;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::GetLocaleInfoEx;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// O que separa os milhares, se algo separa, e os decimais.
#[derive(Clone, Debug, PartialEq)]
pub struct Formato {
    milhar: String,
    decimal: String,
}
impl Default for Formato {
    fn default() -> Self {
        do_windows(Some(idioma().codigo()))
    }
}
/// O que o Windows usa em um idioma ou, sem nenhum, o que a pessoa escolheu nele.
fn do_windows(idioma: Option<&str>) -> Formato {
    const DECIMAL: u32 = 0x0e;
    const MILHAR: u32 = 0x0f;
    let nome = idioma.map(HSTRING::from);
    let ler = |qual: u32, senao: &str| {
        let mut v = [0u16; 8];
        let n = unsafe { GetLocaleInfoEx(nome.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())), qual, Some(&mut v)) };
        // O zero do fim também conta.
        if n > 1 {
            String::from_utf16_lossy(&v[..n as usize - 1])
        } else {
            senao.into()
        }
    };
    Formato { milhar: ler(MILHAR, "."), decimal: ler(DECIMAL, ",") }
}
impl Formato {
    /// A preferência guardada em `language` no perfil; quem nunca a mudou não tem nenhuma.
    pub fn ler(v: &Value) -> Formato {
        let de = |milhar: &str, decimal: &str| Formato { milhar: milhar.into(), decimal: decimal.into() };
        match v["number_format"].as_str() {
            Some("comma_decimal") => de(",", "."),
            Some("decimal_comma") => de(".", ","),
            Some("space_comma") => de("\u{a0}", ","),
            Some("quote_decimal") => de("’", "."),
            Some("none") => de("", "."),
            Some("system") => do_windows(None),
            _ => v["language"].as_str().map_or_else(Formato::default, |l| do_windows(Some(l))),
        }
    }
    /// `None` para o que não é número. Sem `casas`, ficam os decimais que vieram.
    pub fn numero(&self, texto: &str, casas: Option<u8>) -> Option<String> {
        let n: f64 = texto.trim().parse().ok().filter(|n: &f64| n.is_finite())?;
        let escrito = format!("{:.*}", casas.unwrap_or_else(|| decimais(texto)).min(15) as usize, n.abs());
        // Um número que se arredonda para zero perde o sinal.
        let sinal = if n < 0.0 && escrito.bytes().any(|b| (b'1'..=b'9').contains(&b)) { "-" } else { "" };
        let (inteiro, resto) = escrito.split_once('.').map_or((escrito.as_str(), None), |(i, r)| (i, Some(r)));
        let mut s = String::from(sinal);
        for (i, c) in inteiro.chars().enumerate() {
            if i > 0 && (inteiro.len() - i) % 3 == 0 {
                s += &self.milhar;
            }
            s.push(c);
        }
        if let Some(r) = resto {
            s += &self.decimal;
            s += r;
        }
        Some(s)
    }
}
/// Quantos decimais um número escrito tem.
pub fn decimais(texto: &str) -> u8 {
    texto.trim().split_once('.').map_or(0, |(_, r)| r.bytes().take_while(u8::is_ascii_digit).count().min(255) as u8)
}
/// `1.5` em `h` vira `1h 30min`. `None` para outras unidades.
pub fn duracao(texto: &str, unidade: &str, casas: Option<u8>) -> Option<String> {
    let (menor, cabem) = match unidade {
        "d" => ("h", 24.0),
        "h" => ("min", 60.0),
        "min" => ("s", 60.0),
        _ => return None,
    };
    let n: f64 = texto.trim().parse().ok().filter(|n: &f64| n.is_finite())?;
    let n = if casas == Some(0) { n.round() } else { n };
    // Em ponto flutuante, muita conta exata para um triz antes do inteiro.
    let total = ((n.abs() * cabem * 1e6).round() / 1e6).floor();
    let (inteiras, resto) = ((total / cabem).floor(), total % cabem);
    let sinal = if n < 0.0 && total > 0.0 { "-" } else { "" };
    Some(if resto > 0.0 { format!("{sinal}{inteiras}{unidade} {resto}{menor}") } else { format!("{sinal}{inteiras}{unidade}") })
}
/// O dia e o mês. Em inglês o mês vai por extenso: a ordem dos números muda de um país para outro.
fn dia_e_mes(d: i64, m: i64) -> String {
    const MESES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    match idioma() {
        Idioma::Portugues => format!("{d:02}/{m:02}"),
        Idioma::Ingles => format!("{} {d}", MESES[(m - 1).clamp(0, 11) as usize]),
    }
}
/// Um instante em ISO 8601 no horário daqui: `14:32` se for hoje, `28/12 14:32` se não.
pub fn instante(texto: &str) -> Option<String> {
    let t = local(segundos(texto)?)?;
    let hora = format!("{:02}:{:02}", t.wHour, t.wMinute);
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    let hoje = local(agora).is_some_and(|h| (h.wYear, h.wMonth, h.wDay) == (t.wYear, t.wMonth, t.wDay));
    Some(if hoje { hora } else { format!("{} {hora}", dia_e_mes(t.wDay as i64, t.wMonth as i64)) })
}
fn local(segundos: i64) -> Option<SYSTEMTIME> {
    // O Windows conta centenas de nanossegundos desde 1601.
    let n = u64::try_from(segundos.checked_add(11_644_473_600)?).ok()?.checked_mul(10_000_000)?;
    let (mut geral, mut daqui) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&FILETIME { dwLowDateTime: n as u32, dwHighDateTime: (n >> 32) as u32 }, &mut geral).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &geral, &mut daqui).ok()?;
    }
    Some(daqui)
}
/// `2026-12-30` vira `30/12/2026`.
pub fn data(texto: &str) -> Option<String> {
    let (a, m, d) = dia(texto)?;
    Some(dia_e_mes(d, m) + if idioma() == Idioma::Ingles { ", " } else { "/" } + &format!("{a:04}"))
}
/// Um número só com algarismos.
fn natural(s: &str) -> Option<i64> {
    s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse().ok())?
}
fn dia(s: &str) -> Option<(i64, i64, i64)> {
    let mut p = s.split('-');
    let (a, m, d) = (p.next()?, p.next()?, p.next()?);
    if p.next().is_some() || (a.len(), m.len(), d.len()) != (4, 2, 2) {
        return None;
    }
    let (a, m, d) = (natural(a)?, natural(m)?, natural(d)?);
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some((a, m, d))
}
/// Segundos desde 1970 de um texto em ISO 8601.
fn segundos(texto: &str) -> Option<i64> {
    let (a, m, d) = dia(texto.get(..10)?)?;
    let resto = texto.get(10..)?.strip_prefix(['T', ' '])?;
    let hora = resto.get(..8)?;
    let mut p = hora.split(':').map(natural);
    let (h, min, s) = (p.next()??, p.next()??, p.next()??);
    let fuso = resto.get(8..)?.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let desvio = if fuso == "Z" {
        0
    } else {
        let sinal = if fuso.starts_with('-') { -1 } else { 1 };
        let (fh, fm) = fuso.strip_prefix(['+', '-'])?.split_once(':')?;
        sinal * (natural(fh)? * 3600 + natural(fm)? * 60)
    };
    // Os dias desde 1970, com o ano começando em março para o dia a mais ficar no fim.
    let (a, m) = if m > 2 { (a, m - 3) } else { (a - 1, m + 9) };
    let dias = a * 365 + a.div_euclid(4) - a.div_euclid(100) + a.div_euclid(400) + (153 * m + 2) / 5 + d - 1 - 719_468;
    Some(dias * 86400 + h * 3600 + min * 60 + s - desvio)
}

/// Os nomes dos estados, no idioma da interface.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Traducoes(HashMap<String, String>);
impl Traducoes {
    /// Respostas de `frontend/get_translations`. Só ficam os estados do que a Casa Pill mostra.
    pub fn ler(respostas: &[Value]) -> Self {
        let serve = |k: &str| {
            let p: Vec<&str> = k.splitn(7, '.').collect();
            matches!(p[..], ["component", "sensor", "entity_component", _, "state", ..] | ["component", _, "entity", "sensor", _, "state", _])
        };
        let todas = respostas.iter().filter_map(|r| r["resources"].as_object()).flatten();
        Self(todas.filter(|(k, _)| serve(k)).filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
    }
    /// Na ordem do painel oficial: a do próprio item, a da classe dele e a do tipo.
    pub fn estado(&self, dominio: &str, origem: &str, chave: Option<&str>, classe: &str, estado: &str) -> Option<&str> {
        let do_item = chave.map(|c| format!("component.{origem}.entity.{dominio}.{c}.state.{estado}"));
        let da_classe = (!classe.is_empty()).then(|| format!("component.{dominio}.entity_component.{classe}.state.{estado}"));
        let do_tipo = format!("component.{dominio}.entity_component._.state.{estado}");
        [do_item, da_classe, Some(do_tipo)].into_iter().flatten().find_map(|k| self.0.get(&k)).map(String::as_str)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn numeros_no_formato_do_perfil() {
        let f = |v: Value| Formato::ler(&v);
        for (formato, sai) in
            [("comma_decimal", "1,234,567.89"), ("decimal_comma", "1.234.567,89"), ("space_comma", "1\u{a0}234\u{a0}567,89"), ("quote_decimal", "1’234’567.89"), ("none", "1234567.89")]
        {
            assert_eq!(f(json!({ "language": "en", "number_format": formato })).numero("1234567.891", Some(2)).unwrap(), sai, "{formato}");
        }
        assert_eq!(f(json!({ "language": "pt-BR", "number_format": "language" })).numero("1234.5", None).unwrap(), "1.234,5");
        assert_eq!(f(json!({ "language": "en", "number_format": "language" })).numero("1234.5", None).unwrap(), "1,234.5");
        assert_eq!(f(Value::Null), Formato::default());
        assert_eq!(Formato::default().numero("24.6", None).unwrap(), "24,6");
    }
    #[test]
    fn casas_decimais() {
        let f = Formato::ler(&json!({ "number_format": "decimal_comma" }));
        for (texto, casas, sai) in [
            ("24.62", Some(1), "24,6"),
            ("24", Some(1), "24,0"),
            ("24.60", None, "24,60"),
            ("-0.4", Some(0), "0"),
            ("-3", None, "-3"),
            ("-1234.5", None, "-1.234,5"),
            ("999", None, "999"),
            ("0", None, "0"),
            ("1e3", None, "1.000"),
        ] {
            assert_eq!(f.numero(texto, casas).as_deref(), Some(sai), "{texto}");
        }
        for ruim in ["", "abc", "nan", "inf", "24,6", "2026-12-30"] {
            assert_eq!(f.numero(ruim, None), None, "{ruim}");
        }
        assert_eq!((decimais("24.62"), decimais("24"), decimais("")), (2, 0, 0));
    }
    #[test]
    fn duracoes_como_no_painel() {
        for (v, u, casas, sai) in [
            ("1.15", "h", None, "1h 9min"),
            ("2", "h", None, "2h"),
            ("0", "min", None, "0min"),
            ("90.5", "min", None, "90min 30s"),
            ("1.5", "d", None, "1d 12h"),
            ("1.6", "h", Some(0), "2h"),
            ("-1.5", "h", None, "-1h 30min"),
        ] {
            assert_eq!(duracao(v, u, casas).as_deref(), Some(sai), "{v} {u}");
        }
        assert!(duracao("5", "s", None).is_none() && duracao("x", "h", None).is_none());
    }
    #[test]
    fn datas_e_horas() {
        assert_eq!(segundos("1970-01-02T00:00:00+00:00"), Some(86400));
        assert_eq!(segundos("2026-12-30T14:32:10.123456+00:00"), segundos("2026-12-30T11:32:10-03:00"));
        assert_eq!(segundos("2024-02-29T00:00:00Z"), Some(1709164800));
        for ruim in ["", "ontem", "2026-13-01T00:00:00Z", "2026-12-30", "2026-12-30T14:32"] {
            assert_eq!(segundos(ruim), None, "{ruim}");
        }
        // O horário daqui depende do computador; a forma, não.
        let longe = instante("2001-06-15T12:00:00+00:00").unwrap();
        assert!(longe.len() == 11 && longe.as_bytes()[2] == b'/' && longe.as_bytes()[8] == b':', "{longe}");
        assert!(instante("agora").is_none());
        assert_eq!(data("2026-12-30").as_deref(), Some("30/12/2026"));
        assert!(data("2026-12").is_none() && data("texto").is_none());
    }
    #[test]
    fn traducoes_do_mais_ao_menos_especifico() {
        let t = Traducoes::ler(&[
            json!({ "resources": { "component.sensor.entity_component._.state.ok": "Certo", "component.sensor.entity_component.enum.state.ok": "Certo da classe", "component.sensor.entity_component._.name": "Sensor" } }),
            json!({ "resources": { "component.lavadora.entity.sensor.fase.state.ok": "Certo da lavadora" } }),
            Value::Null,
        ]);
        assert_eq!(t.estado("sensor", "lavadora", Some("fase"), "enum", "ok"), Some("Certo da lavadora"));
        assert_eq!(t.estado("sensor", "lavadora", None, "enum", "ok"), Some("Certo da classe"));
        assert_eq!(t.estado("sensor", "outra", Some("fase"), "", "ok"), Some("Certo"));
        assert_eq!(t.estado("sensor", "outra", None, "", "sumiu"), None);
        assert_eq!(t.0.len(), 3, "o que não é estado não fica");
    }
}
