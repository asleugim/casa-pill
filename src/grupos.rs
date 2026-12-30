//! Os sensores do painel juntos por cômodo ou por aparelho, com rótulos curtos, e como os cartões enchem as fileiras.
use crate::casa::Entidade;
use crate::nomes::{eletrica, maiuscula, medida, o_que_mede, sem_o_inicio};

pub const COLUNAS: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Grupo {
    /// Vazio para um sensor sozinho, sem cômodo nem aparelho.
    pub titulo: String,
    /// A posição de cada sensor na lista recebida e o rótulo dele.
    pub itens: Vec<(usize, String)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Chave<'a> {
    Comodo(&'a str),
    Aparelho(&'a str),
    Nenhuma,
}

/// Uma temperatura pertence ao cômodo; o consumo e o que só o aparelho explica ficam com ele. Vale a ordem de chegada.
pub fn agrupar<'a>(v: &[Entidade], comodo: impl Fn(&str) -> Option<&'a str>, aparelho: impl Fn(&str) -> Option<&'a str>) -> Vec<Grupo> {
    let cheio = |s: &&str| !s.trim().is_empty();
    let mut grupos: Vec<(Chave, Vec<usize>)> = vec![];
    for (i, e) in v.iter().enumerate() {
        let (c, a) = (comodo(&e.id).filter(cheio).map(Chave::Comodo), aparelho(&e.id).filter(cheio).map(Chave::Aparelho));
        let chave = if medida(&e.classe).is_some() && !eletrica(&e.classe) { c.or(a) } else { a.or(c) }.unwrap_or(Chave::Nenhuma);
        match grupos.iter_mut().find(|g| g.0 == chave && chave != Chave::Nenhuma) {
            Some(g) => g.1.push(i),
            None => grupos.push((chave, vec![i])),
        }
    }
    grupos
        .into_iter()
        .map(|(chave, quais)| {
            let (Chave::Comodo(titulo) | Chave::Aparelho(titulo)) = chave else {
                // Sem cabeçalho, só o nome inteiro diz de onde é.
                return Grupo { titulo: String::new(), itens: quais.into_iter().map(|i| (i, colar(&palavras(&v[i].nome)))).collect() };
            };
            let opcoes: Vec<_> = quais.iter().map(|i| opcoes(&v[*i], titulo, aparelho(&v[*i].id).filter(cheio))).collect();
            let (comum, rotulos) = sem_o_comum(&distintos(&opcoes));
            let titulo = if matches!(chave, Chave::Aparelho(_)) { o_que_mede(titulo) } else { titulo.to_string() };
            let titulo = match comum {
                Some(comum) => format!("{titulo} · {comum}"),
                // Um aparelho que só mede uma coisa não precisa dizer o nome duas vezes.
                None if rotulos.len() == 1 && rotulos[0] == titulo => String::new(),
                None => titulo,
            };
            Grupo { titulo, itens: quais.into_iter().zip(rotulos).collect() }
        })
        .collect()
}

/// Os rótulos possíveis de um sensor, do mais curto ao que mais o distingue dos outros.
fn opcoes(e: &Entidade, titulo: &str, aparelho: Option<&str>) -> [String; 3] {
    let inteiro = sem_o_inicio(&e.nome, titulo).unwrap_or(e.nome.clone());
    let curto = medida(&e.classe).map_or(inteiro.clone(), String::from);
    let dono = aparelho.filter(|a| *a != titulo).map_or(inteiro.clone(), String::from);
    [curto, dono, inteiro].map(|s| palavras(&s).join(" "))
}

/// Um rótulo para cada sensor, nenhum repetido.
fn distintos(opcoes: &[[String; 3]]) -> Vec<String> {
    let igual = |a: &String, b: &String| a.to_lowercase() == b.to_lowercase();
    let mut nivel = vec![0; opcoes.len()];
    let mut r = loop {
        let r: Vec<String> = opcoes.iter().zip(&nivel).map(|(o, n)| o[*n].clone()).collect();
        let sobem: Vec<usize> = (0..r.len()).filter(|i| nivel[*i] < 2 && r.iter().filter(|s| igual(s, &r[*i])).count() > 1).collect();
        if sobem.is_empty() {
            break r;
        }
        sobem.into_iter().for_each(|i| nivel[i] += 1);
    };
    // Nem o nome inteiro distingue: só resta contar.
    for i in 1..r.len() {
        if r[..i].iter().any(|s| igual(s, &r[i])) {
            r[i] = (2..).map(|k| format!("{} {k}", r[i])).find(|n| !r.iter().any(|s| igual(s, n))).unwrap_or_default();
        }
    }
    r
}

/// "Aparelhos no 5 GHz" e "Aparelhos no cabo" viram "Aparelhos", "5 GHz" e "Cabo".
fn sem_o_comum(rotulos: &[String]) -> (Option<String>, Vec<String>) {
    let p: Vec<Vec<&str>> = rotulos.iter().map(|s| palavras(s)).collect();
    // A última palavra de cada rótulo nunca sai.
    let ate = if p.len() < 2 { 0 } else { p.iter().map(|x| x.len().saturating_sub(1)).min().unwrap_or(0) };
    let mut n = (0..ate).take_while(|k| p.iter().all(|x| x[*k].to_lowercase() == p[0][*k].to_lowercase())).count();
    if n > 0 && p.iter().any(|x| com_unidade(x[n - 1], x[n])) {
        n -= 1;
    }
    // O "A" de "Fase A" não é artigo.
    let solta = |s: &&str| LIGACOES.contains(s) || s.len() > 1 && LIGACOES.contains(&s.to_lowercase().as_str()) || !s.chars().any(char::is_alphanumeric);
    let titulo = p.first().map_or(0, |x| n - x[..n].iter().rev().take_while(|s| solta(s)).count());
    if titulo == 0 {
        return (None, p.iter().map(|x| colar(x)).collect());
    }
    let rotulo = |x: &Vec<&str>| {
        let s = colar(&x[n..]);
        // "iPhone" e "kWh" já vêm como se escrevem.
        if x[n].chars().any(char::is_uppercase) {
            s
        } else {
            maiuscula(&s)
        }
    };
    (Some(colar(&p[0][..titulo])), p.iter().map(rotulo).collect())
}

const LIGACOES: [&str; 28] =
    ["the", "of", "in", "on", "at", "to", "with", "and", "a", "o", "as", "os", "e", "de", "do", "da", "dos", "das", "em", "no", "na", "nos", "nas", "ao", "à", "com", "para", "por"];
const UNIDADES: [&str; 32] =
    ["ghz", "mhz", "khz", "hz", "w", "kw", "mw", "wh", "kwh", "va", "v", "mv", "a", "ma", "°c", "°f", "°", "%", "b", "kb", "mb", "gb", "tb", "kbps", "mbps", "gbps", "m", "cm", "mm", "km", "l", "hpa"];

fn palavras(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}
fn com_unidade(numero: &str, unidade: &str) -> bool {
    numero.starts_with(|c: char| c.is_ascii_digit()) && numero.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.')) && UNIDADES.contains(&unidade.to_lowercase().as_str())
}
/// Junta as palavras; entre um número e a unidade vai um espaço que não quebra.
fn colar(p: &[&str]) -> String {
    let mut s = String::new();
    for (i, x) in p.iter().enumerate() {
        if i > 0 {
            s.push(if com_unidade(p[i - 1], x) { '\u{a0}' } else { ' ' });
        }
        s.push_str(x);
    }
    s
}

/// Quantas colunas cada grupo ocupa, fileira a fileira. O último de cada uma cresce até a borda.
pub fn fileiras(tamanhos: &[usize]) -> Vec<Vec<usize>> {
    let mut f: Vec<Vec<usize>> = vec![];
    for n in tamanhos.iter().map(|n| (*n).min(COLUNAS)) {
        match f.last_mut() {
            Some(u) if u.iter().sum::<usize>() + n <= COLUNAS => u.push(n),
            _ => f.push(vec![n]),
        }
    }
    for u in &mut f {
        let sobra = COLUNAS - u.iter().sum::<usize>();
        *u.last_mut().unwrap() += sobra;
    }
    f
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    /// Cada sensor é (nome, classe, cômodo, aparelho). Volta título e rótulos, com espaços comuns.
    fn grupos(v: &[(&str, &str, &str, &str)]) -> Vec<(String, Vec<String>)> {
        let e: Vec<_> = v
            .iter()
            .enumerate()
            .map(|(i, s)| Entidade::ler(&json!({ "entity_id": format!("sensor.{i}"), "state": "1", "attributes": { "friendly_name": s.0, "device_class": s.1 } })).unwrap())
            .collect();
        let qual = |id: &str| v[id[7..].parse::<usize>().unwrap()];
        let g = agrupar(&e, |id| Some(qual(id).2), |id| Some(qual(id).3));
        let mut todos: Vec<usize> = g.iter().flat_map(|g| g.itens.iter().map(|i| i.0)).collect();
        todos.sort();
        assert_eq!(todos, (0..v.len()).collect::<Vec<_>>(), "ninguém some nem se repete");
        g.into_iter().map(|g| (g.titulo.replace('\u{a0}', " "), g.itens.into_iter().map(|i| i.1.replace('\u{a0}', " ")).collect())).collect()
    }
    fn g(titulo: &str, rotulos: &[&str]) -> (String, Vec<String>) {
        (titulo.into(), rotulos.iter().map(|s| s.to_string()).collect())
    }
    const TH: &str = "Temperature & Humidity Sensor";
    const ROT: &str = "Roteador Norte";

    #[test]
    fn em_ingles_tambem_junta() {
        let v = [("Router Devices on 5 GHz", "", "", "Router"), ("Router Devices on cable", "", "", "Router")];
        assert_eq!(grupos(&v), [("Router · Devices".to_string(), vec!["5 GHz".to_string(), "Cable".to_string()])]);
    }
    #[test]
    fn os_seis_da_casa() {
        let v = [
            ("Temperature & Humidity Sensor Temperatura", "temperature", "Varanda", TH),
            ("Temperature & Humidity Sensor Umidade", "humidity", "Varanda", TH),
            ("Tomada do servidor Potência", "power", "Sala de estar", "Tomada do servidor"),
            ("Roteador Norte Aparelhos no 2,4 GHz", "", "", ROT),
            ("Roteador Norte Aparelhos no 5 GHz", "", "", ROT),
            ("Roteador Norte Aparelhos no cabo", "", "", ROT),
        ];
        let certo = [g("Varanda", &["Temperatura", "Umidade"]), g("Servidor", &["Potência"]), g("Roteador Norte · Aparelhos", &["2,4 GHz", "5 GHz", "Cabo"])];
        assert_eq!(grupos(&v), certo);
        // O roteador estar em um cômodo não muda nada.
        assert_eq!(grupos(&v.map(|s| (s.0, s.1, if s.3 == ROT { "Sala de estar" } else { s.2 }, s.3))), certo);
        // Os grupos vêm na ordem em que aparecem, mesmo intercalados.
        assert_eq!(grupos(&[v[3], v[0], v[4], v[2], v[1]]), [g("Roteador Norte · Aparelhos", &["2,4 GHz", "5 GHz"]), g("Varanda", &["Temperatura", "Umidade"]), g("Servidor", &["Potência"])]);
    }
    #[test]
    fn o_consumo_e_de_quem_esta_na_tomada() {
        let t = |n, c| (n, c, "Sala de estar", "Tomada do servidor");
        let v = [t("Tomada do servidor Potência", "power"), t("Tomada do servidor Energia", "energy"), t("Tomada do servidor Tensão", "voltage"), ("Sonda", "temperature", "Sala de estar", "Sonda")];
        assert_eq!(grupos(&v), [g("Servidor", &["Potência", "Energia", "Tensão"]), g("Sala de estar", &["Temperatura"])]);
        assert_eq!(grupos(&[("Potência", "power", "Cozinha", "")]), [g("Cozinha", &["Potência"])], "sem aparelho, resta o cômodo");
    }
    #[test]
    fn repetidos_se_distinguem() {
        let t = "temperature";
        assert_eq!(
            grupos(&[("Freezer Temperatura", t, "Cozinha", "Freezer"), ("Forno Temperatura", t, "Cozinha", "Forno"), ("Ar", "humidity", "Cozinha", "Ar")]),
            [g("Cozinha", &["Freezer", "Forno", "Umidade"])]
        );
        assert_eq!(grupos(&[("Porta fria", t, "Cozinha", "Geladeira"), ("Gaveta", t, "Cozinha", "Geladeira")]), [g("Cozinha", &["Porta fria", "Gaveta"])], "o mesmo aparelho não distingue");
        assert_eq!(grupos(&[("Freezer Temperatura interna", t, "", "Freezer"), ("Freezer Temperatura externa", t, "", "Freezer")]), [g("Freezer · Temperatura", &["Interna", "Externa"])]);
        assert_eq!(grupos(&[("Sonda", t, "Cozinha", ""), ("sonda", t, "Cozinha", ""), ("Sonda", t, "Cozinha", "")]), [g("Cozinha", &["Sonda", "sonda 2", "Sonda 3"])]);
        // O nome do aparelho de um não pode esbarrar na medida do outro.
        assert_eq!(grupos(&[("A", t, "Cozinha", "Umidade"), ("B", t, "Cozinha", "Forno"), ("C", "humidity", "Cozinha", "")]), [g("Cozinha", &["A", "Forno", "C"])]);
    }
    #[test]
    fn sozinho_nao_ganha_cabecalho_inventado() {
        assert_eq!(grupos(&[("Dias de lixo", "", "", ""), ("Fora", "temperature", "", ""), ("Dias de lixo", "", "", "")]), [g("", &["Dias de lixo"]), g("", &["Fora"]), g("", &["Dias de lixo"])]);
        assert_eq!(grupos(&[("Dias de lixo", "", "Cozinha", "")]), [g("Cozinha", &["Dias de lixo"])]);
        assert_eq!(grupos(&[("Dias de lixo", "", "", "Dias de lixo")]), [g("", &["Dias de lixo"])]);
        assert_eq!(grupos(&[("Roteador Norteano", "", "", ROT)]), [g(ROT, &["Roteador Norteano"])]);
    }
    #[test]
    fn mais_de_tres_ficam_juntos() {
        let v = ["Aparelhos no cabo", "Aparelhos no 5 GHz", "Aparelhos na visita", "Tempo ligado"].map(|n| (n, "", "", ROT));
        assert_eq!(grupos(&v), [g(ROT, &["Aparelhos no cabo", "Aparelhos no 5 GHz", "Aparelhos na visita", "Tempo ligado"])]);
        assert_eq!(grupos(&v[..3]), [g("Roteador Norte · Aparelhos", &["No cabo", "No 5 GHz", "Na visita"])]);
    }
    #[test]
    fn o_comum_sai_em_palavras_inteiras_e_nada_fica_vazio() {
        let s = |v: &[&str]| {
            let (t, r) = sem_o_comum(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
            (t.unwrap_or_default().replace('\u{a0}', " "), r.into_iter().map(|r| r.replace('\u{a0}', " ")).collect::<Vec<_>>())
        };
        assert_eq!(s(&["Aparelhos", "Aparelhos no cabo"]), g("", &["Aparelhos", "Aparelhos no cabo"]));
        assert_eq!(s(&["Umidade", "Umidade do solo"]), g("", &["Umidade", "Umidade do solo"]));
        assert_eq!(s(&["Portas", "Portão"]), g("", &["Portas", "Portão"]));
        assert_eq!(s(&["No cabo", "No ar"]), g("", &["No cabo", "No ar"]), "só uma preposição não é cabeçalho");
        assert_eq!(s(&["Rede 5 GHz", "Rede 5 MHz"]), g("Rede", &["5 GHz", "5 MHz"]), "o número fica com a unidade");
        assert_eq!(s(&["Uso de iPhone", "Uso de disco"]), g("Uso", &["iPhone", "Disco"]));
        assert_eq!(s(&["Fase A tensão", "Fase A corrente"]), g("Fase A", &["Tensão", "Corrente"]));
        assert_eq!(s(&["Uso de CPU"]), g("", &["Uso de CPU"]));
    }
    #[test]
    fn numero_e_unidade_nao_se_separam() {
        assert_eq!(colar(&["Aparelhos", "no", "2,4", "GHz"]), "Aparelhos no 2,4\u{a0}GHz");
        assert_eq!(colar(&["Sala", "2", "norte"]), "Sala 2 norte");
    }
    #[test]
    fn as_fileiras_ficam_cheias_e_em_ordem() {
        for (t, f) in [
            (vec![2, 1, 3], vec![vec![2, 1], vec![3]]),
            (vec![1, 2], vec![vec![1, 2]]),
            (vec![1], vec![vec![3]]),
            (vec![1, 1], vec![vec![1, 2]]),
            (vec![2, 2, 1], vec![vec![3], vec![2, 1]]),
            (vec![1, 3, 1, 1], vec![vec![3], vec![3], vec![1, 2]]),
            (vec![1, 5], vec![vec![3], vec![3]]),
            (vec![1; 6], vec![vec![1; 3]; 2]),
            (vec![], vec![]),
        ] {
            assert_eq!(fileiras(&t), f, "{t:?}");
        }
    }
}
