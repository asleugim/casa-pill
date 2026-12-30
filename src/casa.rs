//! O que se sabe da casa: entidades, favoritos e o resumo da pílula. Nada aqui fala com o Windows nem com a rede.
use crate::cores;
use crate::formato::{self, Formato, Traducoes};
use crate::icones::Icones;
use crate::textos::T;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Luz,
    /// TVs e caixas de som.
    Tv,
    Tomada,
    Sensor,
    /// Só gera aviso; nunca é acionado daqui.
    Portao,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entidade {
    pub id: String,
    pub nome: String,
    pub estado: String,
    pub tipo: Tipo,
    pub classe: String,
    pub unidade: String,
    /// O estado é uma medida, e não um texto que por acaso tem algarismos.
    pub numerica: bool,
    /// O aparelho não confirma o que faz: o estado é só o último pedido.
    pub suposta: bool,
    /// De 1 a 100, quando está acesa.
    pub brilho: Option<u8>,
    pub regulavel: bool,
    /// Um grupo de luzes: contá-lo somaria as mesmas lâmpadas duas vezes.
    pub grupo: bool,
    /// Se aceita ser ligado e ser desligado: há TV que só desliga.
    pub comandos: (bool, bool),
    /// O que o item diz de si, como `mdi:fan`; pode ser vazio.
    pub icone: String,
    pub colorida: bool,
    /// Do branco mais quente ao mais frio, em kelvins.
    pub brancos: Option<(u16, u16)>,
    pub luz: Luz,
}
/// O que uma lâmpada acesa mostra.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Luz {
    /// Apagada, ou sem cor para escolher.
    #[default]
    Comum,
    /// Matiz e saturação.
    Cor(u16, u8),
    Branco(u16),
}
impl Luz {
    pub fn rgb(self) -> Option<[u8; 3]> {
        match self {
            Luz::Comum => None,
            Luz::Cor(m, s) => Some(cores::viva(m, s)),
            Luz::Branco(k) => Some(cores::branco(k)),
        }
    }
}

impl Entidade {
    /// `None` para o que não interessa à pílula.
    pub fn ler(v: &Value) -> Option<Entidade> {
        let id = v["entity_id"].as_str()?;
        let a = &v["attributes"];
        let texto = |k: &str| a[k].as_str().unwrap_or_default().to_string();
        let (dominio, resto) = id.split_once('.')?;
        let classe = texto("device_class");
        let recursos = a["supported_features"].as_u64().unwrap_or(0);
        let comandos = if dominio == "media_player" { (recursos & 128 != 0, recursos & 256 != 0) } else { (true, true) };
        let tipo = match dominio {
            "light" => Tipo::Luz,
            "switch" | "input_boolean" | "fan" => Tipo::Tomada,
            // TVs e caixas de som, quando dá para ligar ou desligar.
            "media_player" if comandos.0 || comandos.1 => Tipo::Tv,
            "sensor" => Tipo::Sensor,
            "cover" if matches!(classe.as_str(), "garage" | "gate") => Tipo::Portao,
            "binary_sensor" if classe == "garage_door" => Tipo::Portao,
            _ => return None,
        };
        let nome = texto("friendly_name");
        let modos = a["supported_color_modes"].as_array();
        let algum = |quais: &[&str]| modos.is_some_and(|m| m.iter().filter_map(Value::as_str).any(|x| quais.contains(&x)));
        let kelvin = |k: &str| a[k].as_f64().map(|n| n.round().clamp(1000.0, 12000.0) as u16);
        let luz = match (a["color_mode"].as_str(), a["hs_color"][0].as_f64(), a["hs_color"][1].as_f64()) {
            (Some("color_temp"), ..) => kelvin("color_temp_kelvin").map_or(Luz::Comum, Luz::Branco),
            (Some("hs" | "rgb" | "rgbw" | "rgbww" | "xy"), Some(m), Some(s)) => Luz::Cor(m.round() as u16 % 360, s.round().clamp(0.0, 100.0) as u8),
            _ => Luz::Comum,
        };
        Some(Entidade {
            id: id.to_string(),
            nome: if nome.trim().is_empty() { resto.replace('_', " ") } else { nome },
            estado: v["state"].as_str().unwrap_or("unknown").to_string(),
            tipo,
            classe,
            unidade: texto("unit_of_measurement"),
            numerica: a["unit_of_measurement"].is_string() || a["state_class"].is_string(),
            suposta: a["assumed_state"] == true,
            brilho: a["brightness"].as_f64().map(|b| (b / 255.0 * 100.0).round().clamp(1.0, 100.0) as u8),
            regulavel: tipo == Tipo::Luz && modos.is_some_and(|m| m.iter().any(|x| !matches!(x.as_str(), Some("onoff") | None))),
            grupo: a["entity_id"].is_array(),
            comandos,
            icone: texto("icon"),
            colorida: algum(&["hs", "rgb", "rgbw", "rgbww", "xy"]),
            brancos: algum(&["color_temp"]).then(|| (kelvin("min_color_temp_kelvin").unwrap_or(2000), kelvin("max_color_temp_kelvin").unwrap_or(6500))).filter(|(a, b)| a < b),
            luz,
        })
    }
    /// Um interruptor criado no Home Assistant para automações, sem aparelho por trás.
    pub fn virtual_(&self) -> bool {
        self.id.starts_with("input_boolean.")
    }
    pub fn midia(&self) -> bool {
        self.id.starts_with("media_player.")
    }
    pub fn ligada(&self) -> bool {
        // Uma TV ligada diz o que faz: tocando, pausada, parada.
        self.estado == "on" || self.midia() && self.conhecida() && !matches!(self.estado.as_str(), "off" | "standby")
    }
    /// Se um clique agora teria efeito.
    pub fn acionavel(&self) -> bool {
        self.disponivel()
            && if self.incerta() {
                self.comandos.0 || self.comandos.1
            } else if self.ligada() {
                self.comandos.1
            } else {
                self.comandos.0
            }
    }
    /// Se o aparelho responde, mesmo que não se saiba como ele está.
    pub fn disponivel(&self) -> bool {
        self.estado != "unavailable"
    }
    /// Se há um estado ou um valor para mostrar.
    pub fn conhecida(&self) -> bool {
        !matches!(self.estado.as_str(), "unavailable" | "unknown")
    }
    /// Não dá para saber se está ligada: em vez de trocar um pelo outro, oferecem-se os dois.
    pub fn incerta(&self) -> bool {
        matches!(self.tipo, Tipo::Luz | Tipo::Tv | Tipo::Tomada) && self.disponivel() && (self.suposta || !self.conhecida())
    }
    pub fn aberto(&self) -> bool {
        self.tipo == Tipo::Portao && matches!(self.estado.as_str(), "open" | "opening" | "on")
    }
}

/// O que o cadastro do Home Assistant diz de uma entidade.
#[derive(Clone, Debug, Default, PartialEq)]
struct Ficha {
    comodo: Option<String>,
    aparelho: Option<String>,
    origem: String,
    /// Quantos decimais mostrar, quando o dono ou a integração escolheu.
    casas: Option<u8>,
    /// Com que nome a integração traduz os estados.
    traducao: Option<String>,
    /// De ajuste, de diagnóstico ou escondida pelo dono.
    tecnica: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Casa {
    pub todas: BTreeMap<String, Entidade>,
    fichas: BTreeMap<String, Ficha>,
    pub icones: Icones,
    /// Nomes escolhidos aqui, por item, no lugar dos do Home Assistant.
    pub nomes: BTreeMap<String, String>,
    pub formato: Formato,
    pub textos: Traducoes,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Resumo {
    pub acesas: usize,
    pub temperatura: Option<String>,
    pub potencia: Option<String>,
    /// Nome do primeiro portão aberto.
    pub aberto: Option<String>,
}
impl Resumo {
    pub fn luzes(&self) -> String {
        match self.acesas {
            0 => T::TudoApagado.s().into(),
            1 => T::UmaLuz.s().into(),
            n => T::MuitasLuzes.com(&[&n.to_string()]),
        }
    }
}

/// O que o painel mostra, na ordem.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Painel {
    pub luzes: Vec<Entidade>,
    pub tvs: Vec<Entidade>,
    pub tomadas: Vec<Entidade>,
    pub sensores: Vec<Entidade>,
}

/// Quantos de cada tipo o painel comporta.
pub fn cabem(t: Tipo) -> usize {
    match t {
        Tipo::Luz => 6,
        Tipo::Tv | Tipo::Tomada => 8,
        Tipo::Sensor => usize::MAX,
        Tipo::Portao => 0,
    }
}

impl Casa {
    pub fn trocar(&mut self, lista: &Value) {
        self.todas = lista.as_array().into_iter().flatten().filter_map(|v| self.ler(v)).map(|e| (e.id.clone(), e)).collect();
    }
    pub fn ler(&self, v: &Value) -> Option<Entidade> {
        let mut e = Entidade::ler(v)?;
        if let Some(n) = self.nomes.get(&e.id) {
            e.nome = n.clone();
        }
        Some(e)
    }
    /// Outros nomes escolhidos aqui; valem já para o que se conhece.
    pub fn renomear(&mut self, nomes: BTreeMap<String, String>) {
        self.nomes = nomes;
        for (id, n) in &self.nomes {
            if let Some(e) = self.todas.get_mut(id) {
                e.nome = n.clone();
            }
        }
    }
    /// Os cadastros de cômodos, aparelhos e entidades. Sem eles tudo funciona, só que sem cômodos.
    pub fn fichar(&mut self, comodos: &Value, aparelhos: &Value, entidades: &Value) {
        let par =
            |v: &Value, k: &str, x: &str| -> BTreeMap<String, String> { v.as_array().into_iter().flatten().filter_map(|a| Some((a[k].as_str()?.to_string(), a[x].as_str()?.to_string()))).collect() };
        let (nomes, onde) = (par(comodos, "area_id", "name"), par(aparelhos, "id", "area_id"));
        // O nome que o dono deu vale mais que o de fábrica.
        let mut chamam = par(aparelhos, "id", "name");
        chamam.extend(par(aparelhos, "id", "name_by_user"));
        // Uma parte de um aparelho fica onde ele está, se não tiver um lugar próprio.
        let pais = par(aparelhos, "id", "parent_device_id");
        let do_aparelho = |d: &str| onde.get(d).or_else(|| onde.get(pais.get(d)?)).map(String::as_str);
        let ficha = |e: &Value| {
            let comodo = e["ai"].as_str().or_else(|| do_aparelho(e["di"].as_str()?)).and_then(|a| nomes.get(a)).cloned();
            let ficha = Ficha {
                comodo,
                aparelho: e["di"].as_str().and_then(|d| chamam.get(d)).cloned(),
                origem: e["pl"].as_str().unwrap_or_default().to_string(),
                casas: e["dp"].as_u64().map(|n| n.min(15) as u8),
                traducao: e["tk"].as_str().map(String::from),
                tecnica: !e["ec"].is_null() || e["hb"] == true,
            };
            Some((e["ei"].as_str()?.to_string(), ficha))
        };
        self.fichas = entidades["entities"].as_array().into_iter().flatten().filter_map(ficha).collect();
    }
    pub fn comodo(&self, id: &str) -> Option<&str> {
        self.fichas.get(id)?.comodo.as_deref()
    }
    pub fn aparelho(&self, id: &str) -> Option<&str> {
        self.fichas.get(id)?.aparelho.as_deref()
    }
    pub fn tecnica(&self, id: &str) -> bool {
        self.fichas.get(id).is_some_and(|f| f.tecnica)
    }
    /// De onde vem o que não tem cômodo: `portainer` vira `Portainer`.
    pub fn origem(&self, e: &Entidade) -> String {
        if e.virtual_() {
            return T::Virtuais.s().into();
        }
        let o = self.fichas.get(&e.id).map_or("", |f| f.origem.as_str()).replace('_', " ");
        let mut letras = o.chars();
        letras.next().map_or(T::Outros.s().into(), |c| c.to_uppercase().chain(letras).collect())
    }
    /// Como o valor de um sensor aparece, igual ao painel do Home Assistant: `24,6°`, `58%`, `312,4 W`, `Carregando`.
    pub fn valor(&self, e: &Entidade) -> String {
        self.valores(e).swap_remove(0)
    }
    /// O valor inteiro e, para onde ele não couber, com cada vez menos decimais. Sempre há pelo menos um.
    pub fn valores(&self, e: &Entidade) -> Vec<String> {
        if !e.conhecida() {
            return vec!["–".into()];
        }
        let nada = Ficha::default();
        let ficha = self.fichas.get(&e.id).unwrap_or(&nada);
        let especial = match e.classe.as_str() {
            "timestamp" => formato::instante(&e.estado),
            "date" => formato::data(&e.estado),
            "duration" => formato::duracao(&e.estado, &e.unidade, ficha.casas),
            _ => None,
        };
        if let Some(s) = especial {
            return vec![s];
        }
        let com_unidade = |n: String| match e.unidade.as_str() {
            "" => n,
            "°C" | "°F" => format!("{n}°"),
            "%" => format!("{n}%"),
            u => format!("{n} {u}"),
        };
        let casas = ficha.casas.unwrap_or_else(|| formato::decimais(&e.estado));
        let numeros: Vec<_> = (0..=casas).rev().filter(|_| e.numerica).filter_map(|c| self.formato.numero(&e.estado, Some(c))).map(com_unidade).collect();
        if !numeros.is_empty() {
            return numeros;
        }
        vec![self.textos.estado("sensor", &ficha.origem, ficha.traducao.as_deref(), &e.classe, &e.estado).unwrap_or(&e.estado).to_string()]
    }
    /// O que vale a pena mostrar a quem ainda não escolheu nada.
    fn sugerivel(&self, e: &Entidade) -> bool {
        e.conhecida() && !self.tecnica(&e.id) && (!matches!(e.tipo, Tipo::Tv | Tipo::Tomada) || !e.virtual_() && (e.classe == "outlet" || self.comodo(&e.id).is_some()))
    }
    /// O tipo com que o item aparece: um interruptor com ícone de TV é a TV que ele liga.
    pub fn tipo(&self, e: &Entidade) -> Tipo {
        if e.tipo == Tipo::Tomada && self.icones.escolhido(e).starts_with("mdi:television") {
            Tipo::Tv
        } else {
            e.tipo
        }
    }
    /// Um `state_changed`. Diz se algo que interessa mudou.
    pub fn mudar(&mut self, dados: &Value) -> bool {
        let Some(id) = dados["entity_id"].as_str() else { return false };
        match self.ler(&dados["new_state"]) {
            Some(e) => self.todas.insert(id.to_string(), e.clone()) != Some(e),
            None => self.todas.remove(id).is_some(),
        }
    }
    fn do_tipo(&self, t: Tipo) -> impl Iterator<Item = &Entidade> {
        self.todas.values().filter(move |e| self.tipo(e) == t)
    }
    /// Os favoritos na ordem escolhida ou, sem nenhum, uma seleção inicial.
    pub fn painel(&self, favoritos: &[String]) -> Painel {
        let mut p = Painel::default();
        if favoritos.is_empty() {
            p.luzes = self.do_tipo(Tipo::Luz).filter(|e| self.sugerivel(e)).take(4).cloned().collect();
            p.tvs = self.do_tipo(Tipo::Tv).filter(|e| self.sugerivel(e)).take(4).cloned().collect();
            p.tomadas = self.do_tipo(Tipo::Tomada).filter(|e| self.sugerivel(e)).take(4).cloned().collect();
            p.sensores = ["temperature", "humidity", "power"].iter().filter_map(|c| self.do_tipo(Tipo::Sensor).find(|e| e.classe == *c && self.sugerivel(e)).cloned()).collect();
            return p;
        }
        for e in favoritos.iter().filter_map(|id| self.todas.get(id)) {
            let tipo = self.tipo(e);
            let lista = match tipo {
                Tipo::Luz => &mut p.luzes,
                Tipo::Tv => &mut p.tvs,
                Tipo::Tomada => &mut p.tomadas,
                Tipo::Sensor => &mut p.sensores,
                Tipo::Portao => continue,
            };
            if lista.len() < cabem(tipo) {
                lista.push(e.clone());
            }
        }
        p
    }
    pub fn resumo(&self, painel: &Painel) -> Resumo {
        let sensor = |c: &str| painel.sensores.iter().find(|e| e.classe == c && e.conhecida()).map(|e| self.valor(e));
        Resumo {
            acesas: self.do_tipo(Tipo::Luz).filter(|e| e.ligada() && !e.grupo).count(),
            temperatura: sensor("temperature"),
            potencia: sensor("power"),
            aberto: self.do_tipo(Tipo::Portao).find(|e| e.aberto()).map(|e| e.nome.clone()),
        }
    }
}

/// Um pedido ao Home Assistant, ainda sem o número da mensagem.
#[derive(Clone, Debug, PartialEq)]
pub enum Pedido {
    Ligar(String, bool),
    Brilho(String, u8),
    /// Matiz e saturação.
    Cor(String, u16, u8),
    /// Um branco, em kelvins.
    Branco(String, u16),
}
impl Pedido {
    pub fn id(&self) -> &str {
        match self {
            Pedido::Ligar(id, _) | Pedido::Brilho(id, _) | Pedido::Cor(id, ..) | Pedido::Branco(id, _) => id,
        }
    }
    /// Como o item fica se a casa aceitar.
    pub fn aplicar(&self, e: &mut Entidade) {
        e.estado = if matches!(self, Pedido::Ligar(_, false)) { "off" } else { "on" }.into();
        match *self {
            Pedido::Ligar(..) => {}
            Pedido::Brilho(_, b) => e.brilho = Some(b),
            Pedido::Cor(_, m, s) => e.luz = Luz::Cor(m, s),
            Pedido::Branco(_, k) => e.luz = Luz::Branco(k),
        }
    }
    /// `None` para tudo que não seja luz, TV ou tomada: portões e fechaduras não são acionados daqui.
    pub fn json(&self) -> Option<Value> {
        let (id, servico, dados) = match self {
            Pedido::Ligar(id, sim) => (id, if *sim { "turn_on" } else { "turn_off" }, json!({})),
            Pedido::Brilho(id, b) => (id, "turn_on", json!({ "brightness_pct": b.clamp(&1, &100) })),
            Pedido::Cor(id, m, s) => (id, "turn_on", json!({ "hs_color": [m % 360, s.min(&100)] })),
            Pedido::Branco(id, k) => (id, "turn_on", json!({ "color_temp_kelvin": k })),
        };
        let dominio = id.split_once('.')?.0;
        let pode = match self {
            Pedido::Ligar(..) => matches!(dominio, "light" | "switch" | "input_boolean" | "fan" | "media_player"),
            _ => dominio == "light",
        };
        pode.then(|| json!({ "type": "call_service", "domain": dominio, "service": servico, "service_data": dados, "target": { "entity_id": id } }))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn casa() -> Casa {
        let mut c = Casa::default();
        c.trocar(&json!([
            { "entity_id": "light.sala", "state": "on", "attributes": { "friendly_name": "Sala", "brightness": 179, "supported_color_modes": ["brightness"] } },
            { "entity_id": "light.cozinha", "state": "on", "attributes": { "friendly_name": "Cozinha", "supported_color_modes": ["onoff"] } },
            { "entity_id": "light.todas", "state": "on", "attributes": { "friendly_name": "Todas", "entity_id": ["light.sala", "light.cozinha"] } },
            { "entity_id": "light.quarto", "state": "unavailable", "attributes": {} },
            { "entity_id": "switch.tv", "state": "off", "attributes": { "friendly_name": "TV" } },
            { "entity_id": "sensor.temp", "state": "24.62", "attributes": { "device_class": "temperature", "unit_of_measurement": "°C" } },
            { "entity_id": "sensor.pot", "state": "312.4", "attributes": { "device_class": "power", "unit_of_measurement": "W" } },
            { "entity_id": "cover.portao", "state": "closed", "attributes": { "friendly_name": "Portão", "device_class": "gate" } },
            { "entity_id": "cover.cortina", "state": "open", "attributes": { "device_class": "curtain" } },
            { "entity_id": "lock.porta", "state": "locked", "attributes": {} }
        ]));
        c
    }

    #[test]
    fn resume_sem_contar_grupos_duas_vezes() {
        let c = casa();
        let r = c.resumo(&c.painel(&[]));
        assert_eq!(r, Resumo { acesas: 2, temperatura: Some("24,62°".into()), potencia: Some("312,4 W".into()), aberto: None });
        assert_eq!(r.luzes(), "2 luzes");
    }
    #[test]
    fn brilho_e_regulagem() {
        let c = casa();
        assert_eq!((c.todas["light.sala"].brilho, c.todas["light.sala"].regulavel), (Some(70), true));
        assert_eq!((c.todas["light.cozinha"].brilho, c.todas["light.cozinha"].regulavel), (None, false));
    }
    #[test]
    fn nome_vem_do_id_quando_falta() {
        assert_eq!(casa().todas["light.quarto"].nome, "quarto");
        assert_eq!(casa().todas["sensor.temp"].nome, "temp");
    }
    #[test]
    fn um_nome_escolhido_aqui_vale_mais() {
        let mut c = Casa { nomes: [("light.pc".to_string(), "LED do computador".to_string())].into(), ..Casa::default() };
        let pc = json!({ "entity_id": "light.pc", "state": "on", "attributes": { "friendly_name": "PC_1 Luzes do Gabinete" } });
        c.trocar(&json!([pc]));
        assert_eq!(c.todas["light.pc"].nome, "LED do computador");
        c.mudar(&json!({ "entity_id": "light.pc", "new_state": pc }));
        assert_eq!(c.todas["light.pc"].nome, "LED do computador");
    }
    #[test]
    fn ignora_o_que_nao_controla() {
        let c = casa();
        assert!(!c.todas.contains_key("lock.porta") && !c.todas.contains_key("cover.cortina"));
    }
    #[test]
    fn favoritos_seguem_a_ordem_e_ignoram_os_que_sumiram() {
        let c = casa();
        let p = c.painel(&["light.cozinha".into(), "light.foi_embora".into(), "light.sala".into(), "cover.portao".into()]);
        assert_eq!(p.luzes.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["light.cozinha", "light.sala"]);
        assert!(p.tomadas.is_empty() && p.sensores.is_empty());
    }
    #[test]
    fn nao_sugere_virtuais_nem_o_que_nao_e_aparelho() {
        let mut c = Casa::default();
        let tomada = |id: &str, classe: &str| json!({ "entity_id": id, "state": "on", "attributes": { "device_class": classe } });
        c.trocar(&json!([tomada("input_boolean.raios", ""), tomada("switch.conteiner", ""), tomada("switch.parede", "outlet"), tomada("switch.tv", "")]));
        c.fichar(
            &json!([{ "area_id": "s", "name": "Sala" }]),
            &json!([]),
            &json!({ "entities": [{ "ei": "switch.tv", "ai": "s", "pl": "x" }, { "ei": "input_boolean.raios", "ai": "s", "pl": "x" }] }),
        );
        assert_eq!(c.painel(&[]).tomadas.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["switch.parede", "switch.tv"]);
        assert_eq!(c.painel(&["input_boolean.raios".into()]).tomadas.len(), 1, "escolhido de propósito, aparece");
    }
    #[test]
    fn tv_liga_desliga_e_diz_se_esta_ligada() {
        let tv = |estado: &str, recursos: u64| Entidade::ler(&json!({ "entity_id": "media_player.tv", "state": estado, "attributes": { "device_class": "tv", "supported_features": recursos } }));
        assert!(tv("on", 0).is_none(), "sem ligar nem desligar não serve aqui");
        for (estado, ligada) in [("playing", true), ("idle", true), ("on", true), ("off", false), ("standby", false), ("unavailable", false)] {
            assert_eq!(tv(estado, 384).unwrap().ligada(), ligada, "{estado}");
        }
        assert!(tv("off", 384).unwrap().acionavel() && tv("on", 384).unwrap().acionavel());
        assert!(tv("on", 256).unwrap().acionavel() && !tv("off", 256).unwrap().acionavel(), "só desliga");
        assert!(!tv("unavailable", 384).unwrap().acionavel());
        let v = Pedido::Ligar("media_player.tv".into(), true).json().unwrap();
        assert_eq!((v["domain"].as_str(), v["service"].as_str()), (Some("media_player"), Some("turn_on")));
    }
    fn ids(v: &[Entidade]) -> Vec<&str> {
        v.iter().map(|e| e.id.as_str()).collect()
    }
    /// Duas TVs, uma delas um interruptor que só o cartão do dono diz ser TV, e uma tomada comum, todas na sala.
    fn com_tvs() -> Casa {
        let mut c = Casa::default();
        c.trocar(&json!([
            { "entity_id": "media_player.tv_quarto", "state": "off", "attributes": { "friendly_name": "TV Quarto", "supported_features": 384 } },
            { "entity_id": "switch.tv_da_sala", "state": "on", "attributes": { "friendly_name": "TV da sala" } },
            { "entity_id": "switch.cafeteira", "state": "on", "attributes": { "friendly_name": "Cafeteira" } }
        ]));
        c.fichar(&json!([{ "area_id": "s", "name": "Sala" }]), &json!([]), &json!({ "entities": c.todas.keys().map(|id| json!({ "ei": id, "ai": "s" })).collect::<Vec<_>>() }));
        c
    }
    fn icone_de_tv() -> Icones {
        Icones::ler(&[json!({ "cards": [{ "entity": "switch.tv_da_sala", "icon": "mdi:television" }] })], &json!({}))
    }
    #[test]
    fn interruptor_vira_tv_quando_os_icones_chegam() {
        let mut c = com_tvs();
        let tipo = |c: &Casa, id: &str| c.tipo(&c.todas[id]);
        assert_eq!(tipo(&c, "media_player.tv_quarto"), Tipo::Tv);
        assert_eq!(tipo(&c, "switch.tv_da_sala"), Tipo::Tomada, "ainda não se sabe");
        c.icones = icone_de_tv();
        assert_eq!(tipo(&c, "switch.tv_da_sala"), Tipo::Tv);
        assert_eq!(tipo(&c, "switch.cafeteira"), Tipo::Tomada);
    }
    #[test]
    fn o_icone_do_item_so_vale_sem_o_do_painel() {
        let mut c = Casa::default();
        let item = |id: &str, icone: &str| json!({ "entity_id": id, "state": "on", "attributes": { "icon": icone } });
        c.trocar(&json!([item("switch.a", "mdi:television-classic"), item("switch.tv_da_sala", "mdi:fan"), item("switch.c", "mdi:television"), item("light.d", "mdi:television")]));
        c.icones = Icones::ler(&[json!([{ "entity": "switch.tv_da_sala", "icon": "mdi:television" }, { "entity": "switch.c", "icon": "mdi:fan" }])], &json!({}));
        let tipos: Vec<_> = ["switch.a", "switch.tv_da_sala", "switch.c", "light.d"].iter().map(|id| c.tipo(&c.todas[*id])).collect();
        assert_eq!(tipos, [Tipo::Tv, Tipo::Tv, Tipo::Tomada, Tipo::Luz]);
    }
    #[test]
    fn painel_separa_tvs_de_tomadas() {
        let mut c = com_tvs();
        c.icones = icone_de_tv();
        let favoritos = ["switch.tv_da_sala", "switch.cafeteira", "media_player.tv_quarto"].map(String::from);
        let p = c.painel(&favoritos);
        assert_eq!((ids(&p.tvs), ids(&p.tomadas)), (vec!["switch.tv_da_sala", "media_player.tv_quarto"], vec!["switch.cafeteira"]));
        let p = c.painel(&[]);
        assert_eq!((ids(&p.tvs), ids(&p.tomadas)), (vec!["media_player.tv_quarto", "switch.tv_da_sala"], vec!["switch.cafeteira"]));
    }
    #[test]
    fn sugere_ate_quatro_tvs_e_so_com_comodo() {
        let mut c = Casa::default();
        let tv = |i: usize| json!({ "entity_id": format!("media_player.t{i}"), "state": "off", "attributes": { "supported_features": 384 } });
        c.trocar(&json!((0..9).map(tv).collect::<Vec<_>>()));
        assert!(c.painel(&[]).tvs.is_empty(), "sem cômodo pode ser qualquer coisa");
        let fichas: Vec<_> = (2..9).map(|i| json!({ "ei": format!("media_player.t{i}"), "ai": "s" })).collect();
        c.fichar(&json!([{ "area_id": "s", "name": "Sala" }]), &json!([]), &json!({ "entities": fichas }));
        assert_eq!(ids(&c.painel(&[]).tvs), ["media_player.t2", "media_player.t3", "media_player.t4", "media_player.t5"]);
        let todas: Vec<String> = c.todas.keys().cloned().collect();
        assert_eq!(c.painel(&todas).tvs.len(), 8);
    }
    #[test]
    fn sensores_escolhidos_aparecem_todos() {
        let mut c = Casa::default();
        c.trocar(&json!((0..20).map(|i| json!({ "entity_id": format!("sensor.s{i:02}"), "state": "1", "attributes": {} })).collect::<Vec<_>>()));
        let todos: Vec<String> = c.todas.keys().cloned().collect();
        assert_eq!(ids(&c.painel(&todos).sensores), todos);
    }
    #[test]
    fn lampadas_dizem_as_cores_que_tem() {
        let luz = |a: Value| Entidade::ler(&json!({ "entity_id": "light.a", "state": "on", "attributes": a })).unwrap();
        // Uma lâmpada em branco também informa a cor equivalente, que não conta.
        let e = luz(
            json!({ "supported_color_modes": ["color_temp", "hs"], "color_mode": "color_temp", "hs_color": [28.395, 65.723], "color_temp_kelvin": 2700.0, "min_color_temp_kelvin": 2700, "max_color_temp_kelvin": 6500 }),
        );
        assert_eq!((e.colorida, e.brancos, e.luz), (true, Some((2700, 6500)), Luz::Branco(2700)));
        let e = luz(json!({ "supported_color_modes": ["rgb"], "color_mode": "rgb", "hs_color": [359.8, 100] }));
        assert_eq!((e.colorida, e.brancos, e.luz), (true, None, Luz::Cor(0, 100)));
        let e = luz(json!({ "supported_color_modes": ["color_temp"], "color_mode": null }));
        assert_eq!((e.colorida, e.brancos, e.luz), (false, Some((2000, 6500)), Luz::Comum));
        let e = luz(json!({ "supported_color_modes": ["brightness"], "color_mode": "brightness" }));
        assert_eq!((e.colorida, e.brancos, e.luz.rgb()), (false, None, None));
    }
    #[test]
    fn pedidos_de_cor() {
        let dados = |p: Pedido| p.json().map(|v| (v["service"].clone(), v["service_data"].clone()));
        assert_eq!(dados(Pedido::Cor("light.a".into(), 210, 80)), Some((json!("turn_on"), json!({ "hs_color": [210, 80] }))));
        assert_eq!(dados(Pedido::Branco("light.a".into(), 3000)), Some((json!("turn_on"), json!({ "color_temp_kelvin": 3000 }))));
        assert!(dados(Pedido::Cor("switch.a".into(), 1, 1)).is_none());
        let mut e = casa().todas["light.quarto"].clone();
        Pedido::Cor("light.quarto".into(), 210, 80).aplicar(&mut e);
        assert_eq!((e.ligada(), e.luz), (true, Luz::Cor(210, 80)));
        Pedido::Ligar("light.quarto".into(), false).aplicar(&mut e);
        assert!(!e.ligada());
    }
    #[test]
    fn mudancas_e_remocao() {
        let mut c = casa();
        let abre = json!({ "entity_id": "cover.portao", "new_state": { "entity_id": "cover.portao", "state": "open", "attributes": { "friendly_name": "Portão", "device_class": "gate" } } });
        assert!(c.mudar(&abre));
        assert!(!c.mudar(&abre), "o mesmo estado não é novidade");
        assert_eq!(c.resumo(&Painel::default()).aberto.as_deref(), Some("Portão"));
        assert!(c.mudar(&json!({ "entity_id": "light.sala", "new_state": null })));
        assert_eq!(c.resumo(&Painel::default()).acesas, 1);
    }
    #[test]
    fn valores_estranhos_nao_quebram() {
        let mut e = casa().todas["sensor.temp"].clone();
        for (estado, sai) in [("unavailable", "–"), ("unknown", "–"), ("-3", "-3°"), ("abc", "abc"), ("0.0", "0,0°"), ("", "")] {
            e.estado = estado.into();
            assert_eq!(casa().valor(&e), sai);
        }
        let mut c = Casa::default();
        c.trocar(&json!({ "nada": 1 }));
        assert!(c.todas.is_empty() && !c.mudar(&json!(null)));
    }
    /// Um sensor com estes atributos e este cadastro, e tudo o que ele pode mostrar.
    fn mostra(estado: &str, atributos: Value, cadastro: Value) -> Vec<String> {
        let mut c = Casa {
            textos: Traducoes::ler(&[json!({ "resources": { "component.lavadora.entity.sensor.fase.state.on": "Lavando", "component.sensor.entity_component._.state.on": "Ligado" } })]),
            ..Casa::default()
        };
        c.trocar(&json!([{ "entity_id": "sensor.a", "state": estado, "attributes": atributos }]));
        let mut ficha = json!({ "ei": "sensor.a", "pl": "lavadora" });
        ficha.as_object_mut().unwrap().extend(cadastro.as_object().unwrap().clone());
        c.fichar(&json!([]), &json!([]), &json!({ "entities": [ficha] }));
        c.valores(&c.todas["sensor.a"])
    }
    #[test]
    fn valores_como_no_painel() {
        let nada = || json!({});
        let w = || json!({ "unit_of_measurement": "W" });
        assert_eq!(mostra("1234.567", w(), json!({ "dp": 1 })), ["1.234,6 W", "1.235 W"]);
        assert_eq!(mostra("1234.56", w(), nada()), ["1.234,56 W", "1.234,6 W", "1.235 W"]);
        assert_eq!(mostra("24", json!({ "unit_of_measurement": "°C" }), json!({ "dp": 1 })), ["24,0°", "24°"]);
        assert_eq!(mostra("1234", json!({ "state_class": "total" }), nada()), ["1.234"]);
        assert_eq!(mostra("1234", nada(), nada()), ["1234"], "um código não é um número");
        assert_eq!(mostra("12.5", json!({ "unit_of_measurement": "BRL", "device_class": "monetary" }), json!({ "dp": 2 }))[0], "12,50 BRL");
        assert_eq!(mostra("on", nada(), json!({ "tk": "fase" })), ["Lavando"]);
        assert_eq!(mostra("on", nada(), nada()), ["Ligado"]);
        assert_eq!(mostra("off", nada(), json!({ "tk": "fase" })), ["off"]);
        assert_eq!(mostra("90", json!({ "unit_of_measurement": "min", "device_class": "duration" }), nada()), ["90min"]);
        assert_eq!(mostra("5", json!({ "unit_of_measurement": "s", "device_class": "duration" }), nada()), ["5 s"]);
        assert_eq!(mostra("2026-12-30", json!({ "device_class": "date" }), nada()), ["30/12/2026"]);
        assert_eq!(mostra("quando der", json!({ "device_class": "timestamp" }), nada()), ["quando der"]);
    }
    #[test]
    fn a_parte_fica_onde_esta_o_aparelho() {
        let mut c = casa();
        let aparelhos = json!([{ "id": "pai", "area_id": "s" }, { "id": "filho", "area_id": null, "parent_device_id": "pai" }, { "id": "outro", "area_id": "q", "parent_device_id": "pai" }, { "id": "neto", "parent_device_id": "filho" }]);
        let de = |ei: &str, di: &str| json!({ "ei": ei, "di": di });
        c.fichar(
            &json!([{ "area_id": "s", "name": "Sala" }, { "area_id": "q", "name": "Quarto" }]),
            &aparelhos,
            &json!({ "entities": [de("light.sala", "filho"), de("light.cozinha", "outro"), de("switch.tv", "neto")] }),
        );
        assert_eq!((c.comodo("light.sala"), c.comodo("light.cozinha"), c.comodo("switch.tv")), (Some("Sala"), Some("Quarto"), None));
    }
    #[test]
    fn sem_certeza_oferece_os_dois() {
        let e = |id: &str, estado: &str, suposto: bool| Entidade::ler(&json!({ "entity_id": id, "state": estado, "attributes": { "assumed_state": suposto, "supported_features": 384 } })).unwrap();
        for (id, estado, suposto, incerta, acionavel) in [
            ("switch.a", "unknown", false, true, true),
            ("switch.a", "on", true, true, true),
            ("light.a", "off", false, false, true),
            ("light.a", "unavailable", true, false, false),
            ("media_player.a", "unknown", false, true, true),
        ] {
            let e = e(id, estado, suposto);
            assert_eq!((e.incerta(), e.acionavel()), (incerta, acionavel), "{id} {estado}");
        }
        assert!(!e("sensor.a", "unknown", false).incerta() && !e("media_player.a", "unknown", false).ligada());
    }
    #[test]
    fn pedidos_so_para_luz_e_tomada() {
        let v = Pedido::Brilho("light.sala".into(), 0).json().unwrap();
        assert_eq!(v, json!({ "type": "call_service", "domain": "light", "service": "turn_on", "service_data": { "brightness_pct": 1 }, "target": { "entity_id": "light.sala" } }));
        assert_eq!(Pedido::Ligar("switch.tv".into(), false).json().unwrap()["service"], "turn_off");
        assert!(Pedido::Ligar("cover.portao".into(), true).json().is_none());
        assert!(Pedido::Ligar("lock.porta".into(), false).json().is_none());
        assert!(Pedido::Brilho("switch.tv".into(), 5).json().is_none());
    }
}
