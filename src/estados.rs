//! Os estados da casa como o Home Assistant os manda por `subscribe_entities`: tudo na primeira vez e, depois, só o que mudou.
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// O que um aviso trouxe, no formato que a casa já lê.
#[derive(Clone, Debug, PartialEq)]
pub enum Novidade {
    /// A lista inteira.
    Tudo(Value),
    /// Um `{ entity_id, new_state }` para cada item que entrou, mudou ou saiu.
    Mudou(Vec<Value>),
}
/// Vale por uma conexão: o primeiro aviso de cada uma traz a casa inteira.
#[derive(Default)]
pub struct Estados {
    todos: BTreeMap<String, Value>,
    comecou: bool,
}
impl Estados {
    pub fn aplicar(&mut self, aviso: &Value) -> Novidade {
        let nada = Map::new();
        let parte = |k: &str| aviso[k].as_object().unwrap_or(&nada);
        let mut mudou = vec![];
        for (id, v) in parte("a") {
            let novo = json!({ "entity_id": id, "state": v["s"], "attributes": v["a"].as_object().unwrap_or(&nada) });
            self.todos.insert(id.clone(), novo.clone());
            mudou.push(json!({ "entity_id": id, "new_state": novo }));
        }
        for (id, v) in parte("c") {
            // De um item que não se conhece não há o que mudar.
            let Some(e) = self.todos.get_mut(id) else { continue };
            let (mais, menos) = (&v["+"], &v["-"]["a"]);
            if !mais["s"].is_null() {
                e["state"] = mais["s"].clone();
            }
            if let Some(a) = e["attributes"].as_object_mut() {
                a.extend(mais["a"].as_object().unwrap_or(&nada).clone());
                menos.as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|n| drop(a.remove(n)));
            }
            mudou.push(json!({ "entity_id": id, "new_state": e }));
        }
        for id in aviso["r"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if self.todos.remove(id).is_some() {
                mudou.push(json!({ "entity_id": id, "new_state": null }));
            }
        }
        if !std::mem::replace(&mut self.comecou, true) {
            return Novidade::Tudo(self.todos.values().cloned().collect());
        }
        Novidade::Mudou(mudou)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn com_a_sala() -> Estados {
        let mut e = Estados::default();
        let tudo = e.aplicar(&json!({ "a": { "light.sala": { "s": "on", "a": { "friendly_name": "Sala", "brightness": 10 }, "c": "x", "lc": 1.5 } } }));
        assert_eq!(tudo, Novidade::Tudo(json!([{ "entity_id": "light.sala", "state": "on", "attributes": { "friendly_name": "Sala", "brightness": 10 } }])));
        e
    }
    fn mudou(id: &str, novo: Value) -> Novidade {
        Novidade::Mudou(vec![json!({ "entity_id": id, "new_state": novo })])
    }

    #[test]
    fn so_o_que_mudou_muda() {
        let mut e = com_a_sala();
        let sala = |estado: &str, a: Value| mudou("light.sala", json!({ "entity_id": "light.sala", "state": estado, "attributes": a }));
        assert_eq!(e.aplicar(&json!({ "c": { "light.sala": { "+": { "a": { "brightness": 90 } } } } })), sala("on", json!({ "friendly_name": "Sala", "brightness": 90 })));
        assert_eq!(e.aplicar(&json!({ "c": { "light.sala": { "+": { "s": "off", "lc": 2 }, "-": { "a": ["brightness"] } } } })), sala("off", json!({ "friendly_name": "Sala" })));
        // Um atributo pode sair e voltar com outro valor no mesmo aviso só se vier em listas diferentes: vale o que sai.
        assert_eq!(e.aplicar(&json!({ "c": { "light.sala": { "+": { "a": { "effect": "x", "y": 1 } }, "-": { "a": ["effect"] } } } })), sala("off", json!({ "friendly_name": "Sala", "y": 1 })));
    }
    #[test]
    fn itens_entram_e_saem() {
        let mut e = com_a_sala();
        let nova = json!({ "entity_id": "switch.a", "state": "off", "attributes": {} });
        assert_eq!(e.aplicar(&json!({ "a": { "switch.a": { "s": "off", "a": {} } } })), mudou("switch.a", nova));
        assert_eq!(e.aplicar(&json!({ "r": ["light.sala"] })), mudou("light.sala", Value::Null));
        assert_eq!(e.aplicar(&json!({ "r": ["light.sala"] })), Novidade::Mudou(vec![]), "já tinha saído");
        assert_eq!(e.aplicar(&json!({ "c": { "light.sala": { "+": { "s": "on" } } } })), Novidade::Mudou(vec![]), "não se conhece");
    }
    #[test]
    fn uma_casa_vazia_tambem_comeca() {
        let mut e = Estados::default();
        assert_eq!(e.aplicar(&json!({ "a": {} })), Novidade::Tudo(json!([])));
        assert_eq!(e.aplicar(&json!({ "qualquer": 1 })), Novidade::Mudou(vec![]));
    }
}
