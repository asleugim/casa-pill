//! A escolha de favoritos: o que entra na lista, em que ordem e em que grupos.
use crate::casa::{Casa, Entidade, Tipo};
use crate::textos::T;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Aba {
    #[default]
    Escolhidos,
    Luzes,
    Tvs,
    Tomadas,
    Sensores,
}
pub const ABAS: [Aba; 5] = [Aba::Escolhidos, Aba::Luzes, Aba::Tvs, Aba::Tomadas, Aba::Sensores];
impl Aba {
    pub fn nome(self) -> &'static str {
        match self {
            Aba::Escolhidos => T::Escolhidos.s(),
            Aba::Luzes => T::Luzes.s(),
            Aba::Tvs => T::Tvs.s(),
            Aba::Tomadas => T::Tomadas.s(),
            Aba::Sensores => T::Sensores.s(),
        }
    }
    fn tipo(self) -> Option<Tipo> {
        match self {
            Aba::Escolhidos => None,
            Aba::Luzes => Some(Tipo::Luz),
            Aba::Tvs => Some(Tipo::Tv),
            Aba::Tomadas => Some(Tipo::Tomada),
            Aba::Sensores => Some(Tipo::Sensor),
        }
    }
}

/// Em que ponto da escolha se está.
#[derive(Clone, Debug, Default)]
pub struct Escolha {
    pub aba: Aba,
    pub busca: String,
    /// Grupos que a pessoa abriu ou fechou, ao contrário do que começariam.
    pub virados: HashSet<String>,
    /// O que estava escolhido ao abrir a aba: desmarcar ali não faz a linha fugir do ponteiro.
    pub vistos: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Linha<'a> {
    /// `aberto` é `None` quando o grupo não se fecha.
    Grupo {
        chave: String,
        nome: String,
        quantos: usize,
        aberto: Option<bool>,
    },
    Ente {
        e: &'a Entidade,
        sub: String,
    },
}

/// Um grupo maior que isto começa fechado.
const GRANDE: usize = 10;

/// Minúsculas e sem acentos, para achar "escritorio" em "Escritório".
fn simples(s: &str) -> String {
    let limpa = |c: char| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'ê' | 'è' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ô' | 'õ' | 'ò' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        '_' => ' ',
        c => c,
    };
    s.to_lowercase().chars().map(limpa).collect()
}
fn plural(t: Tipo) -> &'static str {
    match t {
        Tipo::Luz => T::Luzes.s(),
        Tipo::Tv => T::Tvs.s(),
        Tipo::Tomada => T::Tomadas.s(),
        Tipo::Sensor => T::Sensores.s(),
        Tipo::Portao => "",
    }
}

/// Quantos itens cada aba tem.
pub fn quantos(casa: &Casa, favoritos: &[String], aba: Aba) -> usize {
    match aba.tipo() {
        None => favoritos.iter().filter(|id| casa.todas.contains_key(*id)).count(),
        Some(t) => casa.todas.values().filter(|e| casa.tipo(e) == t && !casa.tecnica(&e.id)).count(),
    }
}

pub fn linhas<'a>(casa: &'a Casa, x: &Escolha) -> Vec<Linha<'a>> {
    let busca = simples(&x.busca);
    let palavras: Vec<&str> = busca.split_whitespace().collect();
    if !palavras.is_empty() {
        let mut v: Vec<&Entidade> = casa.todas.values().filter(|e| e.tipo != Tipo::Portao).collect();
        v.retain(|e| {
            let onde = simples(&format!("{} {} {}", e.nome, casa.comodo(&e.id).unwrap_or(""), e.id));
            palavras.iter().all(|p| onde.contains(p))
        });
        // O que se usa vem antes do que é só diagnóstico ou não tem lugar na casa.
        v.sort_by_cached_key(|e| (casa.tipo(e) as u8, casa.tecnica(&e.id), casa.comodo(&e.id).is_none(), simples(&e.nome), e.id.clone()));
        return por_tipo(casa, v);
    }
    let Some(tipo) = x.aba.tipo() else {
        let mut v: Vec<&Entidade> = x.vistos.iter().filter_map(|id| casa.todas.get(id)).filter(|e| e.tipo != Tipo::Portao).collect();
        v.sort_by_key(|e| casa.tipo(e) as u8);
        return por_tipo(casa, v);
    };
    // Cômodos primeiro; depois, o que não tem cômodo, junto por origem.
    let mut grupos: BTreeMap<(bool, String), (String, Vec<&Entidade>)> = BTreeMap::new();
    for e in casa.todas.values().filter(|e| casa.tipo(e) == tipo && !casa.tecnica(&e.id)) {
        let (sem, nome) = match casa.comodo(&e.id) {
            Some(c) => (false, c.to_string()),
            None => (true, casa.origem(e)),
        };
        grupos.entry((sem, simples(&nome))).or_insert_with(|| (nome, vec![])).1.push(e);
    }
    let unico = grupos.len() == 1;
    let mut saida = vec![];
    for ((sem, chave), (nome, mut v)) in grupos {
        let chave = format!("{} {sem} {chave}", tipo as u8);
        let comeca = v.len() <= GRANDE && !v.iter().all(|e| e.virtual_());
        let aberto = unico || comeca != x.virados.contains(&chave);
        saida.push(Linha::Grupo { chave, nome, quantos: v.len(), aberto: (!unico).then_some(aberto) });
        if aberto {
            v.sort_by_cached_key(|e| (!e.disponivel(), simples(&e.nome), e.id.clone()));
            saida.extend(entes(v, |_| String::new()));
        }
    }
    saida
}
fn por_tipo<'a>(casa: &Casa, v: Vec<&'a Entidade>) -> Vec<Linha<'a>> {
    let mut saida = vec![];
    for t in [Tipo::Luz, Tipo::Tv, Tipo::Tomada, Tipo::Sensor] {
        let deste: Vec<_> = v.iter().copied().filter(|e| casa.tipo(e) == t).collect();
        if !deste.is_empty() {
            saida.push(Linha::Grupo { chave: String::new(), nome: plural(t).into(), quantos: deste.len(), aberto: None });
            saida.extend(entes(deste, |e| casa.comodo(&e.id).unwrap_or("").to_string()));
        }
    }
    saida
}
/// Dois nomes iguais só se distinguem pelo código.
fn entes<'a>(v: Vec<&'a Entidade>, sub: impl Fn(&Entidade) -> String) -> Vec<Linha<'a>> {
    let mut vezes: HashMap<&str, usize> = HashMap::new();
    v.iter().for_each(|e| *vezes.entry(&e.nome).or_default() += 1);
    v.iter().map(|e| Linha::Ente { e, sub: if vezes[e.nome.as_str()] > 1 { e.id.clone() } else { sub(e) } }).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::icones::Icones;
    use serde_json::json;

    fn casa() -> Casa {
        let mut l = vec![
            json!({ "entity_id": "light.a", "state": "on", "attributes": { "friendly_name": "Teto" } }),
            json!({ "entity_id": "light.b", "state": "off", "attributes": { "friendly_name": "Teto" } }),
            json!({ "entity_id": "light.c", "state": "off", "attributes": { "friendly_name": "Luminária" } }),
            json!({ "entity_id": "switch.tv", "state": "off", "attributes": { "friendly_name": "TV" } }),
            json!({ "entity_id": "input_boolean.raios", "state": "off", "attributes": { "friendly_name": "Simular Raios" } }),
            json!({ "entity_id": "sensor.pilha", "state": "80", "attributes": { "friendly_name": "Pilha do Escritório" } }),
        ];
        let mut e = vec![
            json!({ "ei": "light.a", "ai": "esc", "pl": "zha" }),
            json!({ "ei": "light.b", "di": "d1", "pl": "zha" }),
            json!({ "ei": "switch.tv", "di": "d1", "ai": "esc", "pl": "tuya" }),
            json!({ "ei": "sensor.pilha", "pl": "zha", "ec": 1 }),
        ];
        for i in 0..200 {
            l.push(json!({ "entity_id": format!("switch.c{i:03}"), "state": "on", "attributes": { "friendly_name": format!("c{i:03} Contêiner") } }));
            e.push(json!({ "ei": format!("switch.c{i:03}"), "pl": "portainer" }));
        }
        let mut c = Casa::default();
        c.trocar(&json!(l));
        c.fichar(&json!([{ "area_id": "esc", "name": "Escritório" }, { "area_id": "sala", "name": "Sala" }]), &json!([{ "id": "d1", "area_id": "sala" }]), &json!({ "entities": e }));
        c
    }
    fn resumo(l: &[Linha]) -> Vec<String> {
        l.iter()
            .map(|l| match l {
                Linha::Grupo { nome, quantos, aberto, .. } => format!(
                    "{nome} {quantos}{}",
                    match aberto {
                        Some(true) => " aberto",
                        Some(false) => " fechado",
                        None => "",
                    }
                ),
                Linha::Ente { e, sub } => format!("- {} [{sub}]", e.id),
            })
            .collect()
    }

    #[test]
    fn a_lista_enorme_vira_grupos_curtos() {
        let c = casa();
        let mut x = Escolha { aba: Aba::Tomadas, ..Escolha::default() };
        assert_eq!(resumo(&linhas(&c, &x)), ["Escritório 1 aberto", "- switch.tv []", "Interruptores virtuais 1 fechado", "Portainer 200 fechado"]);
        let Linha::Grupo { chave, .. } = linhas(&c, &x)[3].clone() else { panic!() };
        x.virados.insert(chave);
        assert_eq!(linhas(&c, &x).len(), 204);
    }
    #[test]
    fn tvs_tem_aba_e_grupo_proprios() {
        let mut c = casa();
        c.mudar(
            &json!({ "entity_id": "media_player.som", "new_state": { "entity_id": "media_player.som", "state": "off", "attributes": { "friendly_name": "Som da TV", "supported_features": 384 } } }),
        );
        c.icones = Icones::ler(&[json!([{ "entity": "switch.tv", "icon": "mdi:television" }])], &json!({}));
        assert_eq!(ABAS.map(Aba::nome), ["Escolhidos", "Luzes", "TVs", "Tomadas", "Sensores"]);
        assert_eq!((quantos(&c, &[], Aba::Tvs), quantos(&c, &[], Aba::Tomadas)), (2, 201));
        let mut x = Escolha { aba: Aba::Tvs, ..Escolha::default() };
        assert_eq!(resumo(&linhas(&c, &x)), ["Escritório 1 aberto", "- switch.tv []", "Outros 1 aberto", "- media_player.som []"]);
        x.aba = Aba::Tomadas;
        assert_eq!(resumo(&linhas(&c, &x)), ["Interruptores virtuais 1 fechado", "Portainer 200 fechado"]);
        // O que tem cômodo vem antes; a busca e os escolhidos têm os mesmos grupos.
        x.busca = "tv".into();
        assert_eq!(resumo(&linhas(&c, &x)), ["TVs 2", "- switch.tv [Escritório]", "- media_player.som []"]);
        let vistos = ["switch.c000", "switch.tv", "light.c"].map(String::from).to_vec();
        assert_eq!(resumo(&linhas(&c, &Escolha { vistos, ..Escolha::default() })), ["Luzes 1", "- light.c []", "TVs 1", "- switch.tv [Escritório]", "Tomadas 1", "- switch.c000 []"]);
    }
    #[test]
    fn o_comodo_vem_da_entidade_ou_do_aparelho() {
        let x = Escolha { aba: Aba::Luzes, ..Escolha::default() };
        assert_eq!(resumo(&linhas(&casa(), &x)), ["Escritório 1 aberto", "- light.a []", "Sala 1 aberto", "- light.b []", "Outros 1 aberto", "- light.c []"]);
    }
    #[test]
    fn busca_sem_acento_em_nome_e_comodo() {
        let busca = |t: &str| resumo(&linhas(&casa(), &Escolha { busca: t.into(), ..Escolha::default() }));
        assert_eq!(busca("escritorio"), ["Luzes 1", "- light.a [Escritório]", "Tomadas 1", "- switch.tv [Escritório]", "Sensores 1", "- sensor.pilha []"]);
        assert_eq!(busca("  SALA teto "), ["Luzes 1", "- light.b [Sala]"]);
        assert_eq!(busca("teto"), ["Luzes 2", "- light.a [light.a]", "- light.b [light.b]"], "nomes iguais mostram o código");
        assert!(busca("nada disso").is_empty());
    }
    #[test]
    fn diagnostico_so_aparece_na_busca() {
        let c = casa();
        assert!(linhas(&c, &Escolha { aba: Aba::Sensores, ..Escolha::default() }).is_empty());
        assert_eq!(quantos(&c, &[], Aba::Sensores), 0);
        assert_eq!(quantos(&c, &["light.a".into(), "light.sumiu".into()], Aba::Escolhidos), 1);
    }
    #[test]
    fn sem_cadastro_a_lista_continua_util() {
        let mut c = casa();
        c.fichar(&json!(null), &json!(null), &json!(null));
        assert_eq!(resumo(&linhas(&c, &Escolha { aba: Aba::Luzes, ..Escolha::default() })), ["Outros 3", "- light.c []", "- light.a [light.a]", "- light.b [light.b]"]);
    }
}
