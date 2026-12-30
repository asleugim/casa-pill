//! Nomes curtos para o painel. O Home Assistant e a escolha de favoritos continuam com os inteiros.
use crate::casa::{Entidade, Tipo};
use crate::textos::T;
use std::collections::HashMap;

/// O que um sensor mede, pela classe que o Home Assistant dá a ele.
pub fn medida(classe: &str) -> Option<&'static str> {
    Some(match classe {
        "temperature" => T::Temperatura.s(),
        "humidity" => T::Umidade.s(),
        "moisture" => T::UmidadeDoSolo.s(),
        "power" => T::Potencia.s(),
        "apparent_power" => T::PotenciaAparente.s(),
        "energy" => T::Energia.s(),
        "current" => T::Corrente.s(),
        "voltage" => T::Tensao.s(),
        "battery" => T::Bateria.s(),
        "illuminance" => T::Luminosidade.s(),
        "pressure" | "atmospheric_pressure" => T::Pressao.s(),
        "carbon_dioxide" => "CO₂",
        "pm25" => "PM2,5",
        "gas" => T::Gas.s(),
        "water" => T::Agua.s(),
        "wind_speed" => T::Vento.s(),
        _ => return None,
    })
}
/// O que passa por uma tomada é do que está ligado nela, e não do cômodo.
pub fn eletrica(classe: &str) -> bool {
    matches!(classe, "power" | "apparent_power" | "energy" | "current" | "voltage")
}
/// O tipo vem no começo em português ("Lâmpada da sala") e no fim em inglês ("Kitchen light"). Valem os dois: os nomes estão no idioma da casa, e não no da tela.
struct Tipos {
    antes: &'static [&'static str],
    depois: &'static [&'static str],
}
const LUZ: Tipos = Tipos { antes: &["lâmpada", "lampada", "luz"], depois: &["light", "lights", "lamp", "bulb"] };
const TOMADA: Tipos = Tipos { antes: &["tomada", "interruptor"], depois: &["plug", "outlet", "socket", "switch"] };
/// "Tomada do servidor" mede o "Servidor".
pub fn o_que_mede(aparelho: &str) -> String {
    sem_a_palavra(aparelho, &TOMADA).unwrap_or(aparelho.into())
}
/// "Lâmpada de Leitura" ao lado de um desenho de lâmpada diz "Leitura".
fn sem_o_tipo(e: &Entidade) -> Option<String> {
    match e.tipo {
        Tipo::Luz => sem_a_palavra(&e.nome, &LUZ),
        Tipo::Tomada => sem_a_palavra(&e.nome, &TOMADA),
        _ => None,
    }
}
fn sem_a_palavra(nome: &str, tipos: &Tipos) -> Option<String> {
    let palavras: Vec<&str> = nome.split_whitespace().collect();
    let uma = |p: Option<&&str>, quais: &[&str]| p.is_some_and(|p| quais.contains(&p.to_lowercase().as_str()));
    let resto = if uma(palavras.first(), tipos.antes) {
        let ligacao = uma(palavras.get(1), &["de", "do", "da", "dos", "das"]);
        &palavras[1 + ligacao as usize..]
    } else if uma(palavras.last(), tipos.depois) {
        &palavras[..palavras.len() - 1]
    } else {
        return None;
    };
    let resto = resto.join(" ");
    // "Luz 2" não pode virar "2".
    if !resto.chars().any(char::is_alphabetic) {
        return None;
    }
    Some(maiuscula(&resto))
}
pub fn maiuscula(s: &str) -> String {
    let mut letras = s.chars();
    letras.next().map_or(String::new(), |c| c.to_uppercase().chain(letras).collect())
}

/// "Roteador Norte Aparelhos conectados", do aparelho "Roteador Norte", diz "Aparelhos conectados".
pub fn sem_o_inicio(nome: &str, inicio: &str) -> Option<String> {
    let resto = nome.strip_prefix(inicio)?.strip_prefix(' ')?.trim();
    (!resto.is_empty()).then(|| resto.to_string())
}

/// O nome curto de cada luz, TV ou tomada. Dois que ficariam iguais guardam o nome inteiro.
pub fn curtos(v: &[Entidade]) -> Vec<String> {
    let nomes: Vec<String> = v.iter().map(|e| sem_o_tipo(e).unwrap_or(e.nome.clone())).collect();
    let mut vezes: HashMap<String, usize> = HashMap::new();
    nomes.iter().for_each(|n| *vezes.entry(n.to_lowercase()).or_default() += 1);
    nomes.into_iter().zip(v).map(|(n, e)| if vezes[&n.to_lowercase()] > 1 { e.nome.clone() } else { n }).collect()
}

/// Uma linha, ou duas quando o texto não cabe em uma. O que passar da segunda é cortado ao desenhar.
pub fn quebrar(s: &str, largura: f32, medir: impl Fn(&str) -> f32) -> (String, Option<String>) {
    if medir(s) <= largura {
        return (s.into(), None);
    }
    let corte = s.match_indices(' ').map(|(i, _)| i).take_while(|i| medir(&s[..*i]) <= largura).last();
    match corte {
        Some(i) => (s[..i].into(), Some(s[i + 1..].into())),
        None => (s.into(), None),
    }
}
/// O que cabe em uma linha, cortado entre palavras. Uma palavra só, comprida demais, é cortada ao desenhar.
pub fn encurtar(s: &str, largura: f32, medir: impl Fn(&str) -> f32) -> String {
    if medir(s) <= largura {
        return s.into();
    }
    let cortes = s.match_indices(' ').map(|(i, _)| format!("{}…", s[..i].trim_end_matches([' ', '·'])));
    cortes.take_while(|c| medir(c) <= largura).last().unwrap_or(s.into())
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    fn so(v: &[(&str, &str, &str)]) -> Vec<String> {
        let v: Vec<_> =
            v.iter().map(|(id, nome, classe)| Entidade::ler(&json!({ "entity_id": id, "state": "on", "attributes": { "friendly_name": nome, "device_class": classe } })).unwrap()).collect();
        curtos(&v)
    }

    #[test]
    fn tira_o_que_o_desenho_ja_diz() {
        let l = [
            ("light.a", "Lâmpada de Leitura Varanda", ""),
            ("light.b", "Lâmpada Pendente Esquerda", ""),
            ("light.c", "Bancada", ""),
            ("light.d", "Luz 2", ""),
            ("light.e", "Luz", ""),
            ("light.f", "Luzia", ""),
        ];
        assert_eq!(so(&l), ["Leitura Varanda", "Pendente Esquerda", "Bancada", "Luz 2", "Luz", "Luzia"]);
        assert_eq!(so(&[("switch.a", "Tomada do servidor", "outlet"), ("switch.b", "TV da sala", "")]), ["Servidor", "TV da sala"]);
    }
    #[test]
    fn em_ingles_o_tipo_vem_no_fim() {
        let l = [("light.a", "Kitchen Light", ""), ("light.b", "Bedside lamp", ""), ("light.c", "Light 2", ""), ("light.d", "Lamp", ""), ("light.e", "Lighthouse", "")];
        assert_eq!(so(&l), ["Kitchen", "Bedside", "Light 2", "Lamp", "Lighthouse"]);
        assert_eq!(so(&[("switch.a", "Coffee maker plug", "outlet"), ("switch.b", "Fan", "")]), ["Coffee maker", "Fan"]);
        assert_eq!(o_que_mede("Server plug"), "Server");
    }
    #[test]
    fn nome_de_tv_fica_inteiro() {
        let tv =
            |id: &str, nome: &str| Entidade::ler(&json!({ "entity_id": id, "state": "on", "attributes": { "friendly_name": nome, "supported_features": 384, "icon": "mdi:television" } })).unwrap();
        let v = [tv("media_player.a", "TV Quarto"), tv("media_player.b", "Tomada Elétrica Show"), tv("switch.c", "TV da sala"), tv("switch.d", "Interruptor da TV Cozinha")];
        assert_eq!(curtos(&v), ["TV Quarto", "Tomada Elétrica Show", "TV da sala", "TV Cozinha"]);
    }
    #[test]
    fn iguais_guardam_o_nome_inteiro() {
        assert_eq!(so(&[("light.a", "Lâmpada Varanda", ""), ("light.b", "Luz da varanda", ""), ("light.c", "Lâmpada Sala", "")]), ["Lâmpada Varanda", "Luz da varanda", "Sala"]);
    }
    #[test]
    fn quebra_entre_palavras_e_so_quando_precisa() {
        let q = |s: &str, w: f32| quebrar(s, w, |t| t.chars().count() as f32);
        assert_eq!(q("TV da sala", 10.0), ("TV da sala".into(), None));
        assert_eq!(q("TV Quarto Crossfade", 10.0), ("TV Quarto".into(), Some("Crossfade".into())));
        assert_eq!(q("Leitura Varanda Norte", 12.0), ("Leitura".into(), Some("Varanda Norte".into())));
        assert_eq!(q("Eletroencefalograma", 5.0), ("Eletroencefalograma".into(), None));
        assert_eq!(q("Aparelhos no 2,4\u{a0}GHz", 17.0), ("Aparelhos no".into(), Some("2,4\u{a0}GHz".into())), "a unidade não fica sozinha");
    }
    #[test]
    fn encurta_entre_palavras() {
        let c = |s: &str, w: f32| encurtar(s, w, |t| t.chars().count() as f32);
        assert_eq!(c("Cabo", 4.0), "Cabo");
        assert_eq!(c("Aparelhos no 2,4\u{a0}GHz", 17.0), "Aparelhos no…");
        assert_eq!(c("Roteador Norte · Aparelhos", 20.0), "Roteador Norte…");
        assert_eq!(c("Eletroencefalograma", 5.0), "Eletroencefalograma");
    }
}
