//! Os ícones do Home Assistant (Material Design Icons 7.4.47, licença Apache 2.0): qual cada item usa e o desenho dele.
use crate::casa::Entidade;
use serde_json::Value;
use smooth_compose::Painter;
use smooth_shapes::color::Color;
use smooth_shapes::geom::{rect, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Uma linha por ícone, em ordem: o nome, um espaço e o caminho SVG em 24 × 24.
static TODOS: &str = include_str!("icones.txt");

fn caminho(nome: &str) -> Option<&'static str> {
    let (mut a, mut b) = (0, TODOS.len());
    while a < b {
        let meio = (a + b) / 2;
        let inicio = TODOS[a..meio].rfind('\n').map_or(a, |i| a + i + 1);
        let fim = TODOS[meio..].find('\n').map_or(TODOS.len(), |i| meio + i);
        let (n, d) = TODOS[inicio..fim].split_once(' ')?;
        match n.cmp(nome) {
            std::cmp::Ordering::Equal => return Some(d),
            std::cmp::Ordering::Less => a = fim + 1,
            std::cmp::Ordering::Greater => b = inicio,
        }
    }
    None
}

type Contornos = Vec<Vec<(f32, f32)>>;

struct Leitor<'a>(&'a str);
impl Leitor<'_> {
    fn pular(&mut self) {
        self.0 = self.0.trim_start_matches([' ', ',']);
    }
    fn letra(&mut self) -> Option<char> {
        self.pular();
        let c = self.0.chars().next().filter(char::is_ascii_alphabetic)?;
        self.0 = &self.0[1..];
        Some(c)
    }
    fn numero(&mut self) -> Option<f32> {
        self.pular();
        let (mut ponto, mut expoente, mut antes) = (false, false, ' ');
        let fim = self
            .0
            .find(|c: char| {
                let segue = match c {
                    '0'..='9' => true,
                    '+' | '-' => antes == ' ' || antes == 'e',
                    '.' => !std::mem::replace(&mut ponto, true) && !expoente,
                    'e' | 'E' => !std::mem::replace(&mut expoente, true),
                    _ => false,
                };
                antes = c.to_ascii_lowercase();
                !segue
            })
            .unwrap_or(self.0.len());
        let n = self.0[..fim].parse().ok()?;
        self.0 = &self.0[fim..];
        Some(n)
    }
    /// As marcas de um arco podem vir coladas no número seguinte.
    fn marca(&mut self) -> Option<bool> {
        self.pular();
        let c = self.0.chars().next().filter(|c| matches!(c, '0' | '1'))?;
        self.0 = &self.0[1..];
        Some(c == '1')
    }
}

/// O caminho SVG em linhas retas curtas.
fn contornos(d: &str) -> Option<Contornos> {
    const PASSOS: usize = 10;
    let mut l = Leitor(d);
    let mut todos: Contornos = vec![];
    let (mut x, mut y) = (0.0, 0.0);
    // O último ponto de controle, para as curvas que continuam a anterior.
    let (mut cubica, mut quadrada) = (None, None);
    let mut comando = l.letra()?;
    loop {
        let rel = comando.is_ascii_lowercase();
        let (bx, by) = if rel { (x, y) } else { (0.0, 0.0) };
        let (era_cubica, era_quadrada) = (cubica.take(), quadrada.take());
        let espelho = |c: Option<(f32, f32)>| c.map_or((x, y), |(cx, cy)| (2.0 * x - cx, 2.0 * y - cy));
        macro_rules! ponto {
            () => {
                (bx + l.numero()?, by + l.numero()?)
            };
        }
        let mut curva = |p: [(f32, f32); 4]| {
            let v = todos.last_mut()?;
            for i in 1..=PASSOS {
                let t = i as f32 / PASSOS as f32;
                let u = 1.0 - t;
                let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                v.push((0..4).fold((0.0, 0.0), |s, i| (s.0 + k[i] * p[i].0, s.1 + k[i] * p[i].1)));
            }
            Some(())
        };
        match comando.to_ascii_uppercase() {
            'M' => {
                (x, y) = ponto!();
                todos.push(vec![(x, y)]);
                // Os pares que seguem um M são linhas.
                comando = if rel { 'l' } else { 'L' };
            }
            'Z' => {
                (x, y) = *todos.last()?.first()?;
                // Desenhar depois de fechar começa outro contorno no mesmo lugar.
                todos.push(vec![(x, y)]);
            }
            'L' => {
                (x, y) = ponto!();
                todos.last_mut()?.push((x, y));
            }
            'H' => {
                x = bx + l.numero()?;
                todos.last_mut()?.push((x, y));
            }
            'V' => {
                y = by + l.numero()?;
                todos.last_mut()?.push((x, y));
            }
            c @ ('C' | 'S') => {
                let um = if c == 'C' { ponto!() } else { espelho(era_cubica) };
                let (dois, fim) = (ponto!(), ponto!());
                curva([(x, y), um, dois, fim])?;
                cubica = Some(dois);
                (x, y) = fim;
            }
            c @ ('Q' | 'T') => {
                let q = if c == 'Q' { ponto!() } else { espelho(era_quadrada) };
                let fim = ponto!();
                let entre = |a: (f32, f32)| (a.0 + (q.0 - a.0) * 2.0 / 3.0, a.1 + (q.1 - a.1) * 2.0 / 3.0);
                curva([(x, y), entre((x, y)), entre(fim), fim])?;
                quadrada = Some(q);
                (x, y) = fim;
            }
            'A' => {
                let (rx, ry, giro) = (l.numero()?.abs(), l.numero()?.abs(), l.numero()?.to_radians());
                let (grande, horario) = (l.marca()?, l.marca()?);
                let fim = ponto!();
                arco(todos.last_mut()?, (x, y), (rx, ry), giro, grande, horario, fim);
                (x, y) = fim;
            }
            _ => return None,
        }
        l.pular();
        if l.0.is_empty() {
            break;
        }
        match l.letra() {
            Some(c) => comando = c,
            None if matches!(comando, 'Z' | 'z') => return None,
            None => {}
        }
    }
    todos.retain(|c| c.len() > 2);
    Some(todos)
}
/// Do jeito que a norma do SVG manda achar o centro de um arco.
fn arco(v: &mut Vec<(f32, f32)>, de: (f32, f32), (mut rx, mut ry): (f32, f32), giro: f32, grande: bool, horario: bool, ate: (f32, f32)) {
    if rx == 0.0 || ry == 0.0 || de == ate {
        return v.push(ate);
    }
    let (s, c) = giro.sin_cos();
    let (dx, dy) = ((de.0 - ate.0) / 2.0, (de.1 - ate.1) / 2.0);
    let (px, py) = (c * dx + s * dy, c * dy - s * dx);
    let falta = (px / rx).powi(2) + (py / ry).powi(2);
    if falta > 1.0 {
        rx *= falta.sqrt();
        ry *= falta.sqrt();
    }
    let (a, b) = ((rx * py).powi(2), (ry * px).powi(2));
    let k = (((rx * ry).powi(2) - a - b) / (a + b)).max(0.0).sqrt() * if grande == horario { -1.0 } else { 1.0 };
    let (qx, qy) = (k * rx * py / ry, -k * ry * px / rx);
    let (cx, cy) = (c * qx - s * qy + (de.0 + ate.0) / 2.0, s * qx + c * qy + (de.1 + ate.1) / 2.0);
    let de_ang = ((py - qy) / ry).atan2((px - qx) / rx);
    let mut volta = ((-py - qy) / ry).atan2((-px - qx) / rx) - de_ang;
    if horario && volta < 0.0 {
        volta += std::f32::consts::TAU;
    } else if !horario && volta > 0.0 {
        volta -= std::f32::consts::TAU;
    }
    let passos = (volta.abs() / 0.2).ceil().max(1.0) as usize;
    for i in 1..passos {
        let (s2, c2) = (de_ang + volta * i as f32 / passos as f32).sin_cos();
        v.push((c * rx * c2 - s * ry * s2 + cx, s * rx * c2 + c * ry * s2 + cy));
    }
    v.push(ate);
}

/// O desenho de `mdi:nome`, guardado depois da primeira vez.
fn desenho(nome: &str) -> Option<Rc<Contornos>> {
    thread_local!(static PRONTOS: RefCell<HashMap<String, Option<Rc<Contornos>>>> = RefCell::default());
    PRONTOS.with_borrow_mut(|p| match p.get(nome) {
        Some(d) => d.clone(),
        None => {
            let d = nome.strip_prefix("mdi:").and_then(caminho).and_then(contornos).map(Rc::new);
            p.insert(nome.into(), d.clone());
            d
        }
    })
}
/// Pinta o ícone no meio de `a`, com `lado` de lado.
pub fn pintar(p: &Painter, nome: &str, a: Rect, lado: f32, cor: Color) {
    let Some(d) = desenho(nome) else { return };
    let k = lado / 24.0;
    let v: Contornos = d.iter().map(|c| c.iter().map(|(x, y)| (x * k, y * k)).collect()).collect();
    p.contours(&v, rect(a.cx() - lado / 2.0, a.cy() - lado / 2.0, lado, lado), cor);
}

/// O que o Home Assistant diz sobre ícones.
#[derive(Clone, Debug, Default)]
pub struct Icones {
    /// Os que o dono escolheu nos cartões dos painéis dele.
    dos_paineis: HashMap<String, String>,
    /// Os de cada tipo de item, por classe e estado.
    dos_tipos: Value,
}
impl Icones {
    /// `paineis` na ordem do Home Assistant: vale o primeiro cartão que escolhe um ícone.
    pub fn ler(paineis: &[Value], tipos: &Value) -> Self {
        let mut i = Self { dos_paineis: HashMap::new(), dos_tipos: tipos["resources"].clone() };
        paineis.iter().for_each(|p| i.percorrer(p));
        i
    }
    fn percorrer(&mut self, v: &Value) {
        match v {
            Value::Array(l) => l.iter().for_each(|x| self.percorrer(x)),
            Value::Object(o) => {
                // Um cartão que só aparece às vezes mostra um caso especial, como "sem conexão".
                if o.contains_key("visibility") {
                    return;
                }
                if let (Some(id), Some(icone)) = (o.get("entity").and_then(Value::as_str), o.get("icon").and_then(Value::as_str)) {
                    if desenho(icone).is_some() && !self.dos_paineis.contains_key(id) {
                        self.dos_paineis.insert(id.into(), icone.into());
                    }
                }
                o.values().for_each(|x| self.percorrer(x));
            }
            _ => {}
        }
    }
    /// O que o dono escolheu no painel ou, sem ele, o que o item diz de si; pode ser vazio ou não ter desenho.
    pub fn escolhido<'a>(&'a self, e: &'a Entidade) -> &'a str {
        self.dos_paineis.get(&e.id).unwrap_or(&e.icone)
    }
    /// Na mesma ordem do Home Assistant: o do cartão, o do item e o do tipo.
    pub fn de(&self, e: &Entidade) -> String {
        let escolhido = self.escolhido(e);
        if desenho(escolhido).is_some() {
            return escolhido.into();
        }
        let dominio = e.id.split('.').next().unwrap_or_default();
        let tipos = &self.dos_tipos[dominio];
        [e.classe.as_str(), "_"].iter().find_map(|c| do_tipo(&tipos[*c], &e.estado)).filter(|i| desenho(i).is_some()).unwrap_or_else(|| {
            // Antes de o Home Assistant responder.
            match dominio {
                "light" => "mdi:lightbulb",
                "media_player" => "mdi:television",
                "sensor" => "mdi:eye",
                _ => "mdi:power-plug",
            }
            .into()
        })
    }
}
fn do_tipo(t: &Value, estado: &str) -> Option<String> {
    let faixa = || {
        let n: f64 = estado.parse().ok()?;
        t["range"].as_object()?.iter().filter_map(|(k, v)| Some((k.parse::<f64>().ok()?, v))).filter(|(k, _)| *k <= n).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, v)| v)
    };
    t["state"].get(estado).or_else(faixa).unwrap_or(&t["default"]).as_str().map(String::from)
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn todos_os_desenhos_se_leem_e_cabem() {
        let mut quantos = 0;
        for l in TODOS.lines() {
            let (n, d) = l.split_once(' ').unwrap();
            assert_eq!(caminho(n), Some(d), "{n}");
            let c = contornos(d).unwrap_or_else(|| panic!("{n}"));
            assert!(!c.is_empty(), "{n}");
            assert!(c.iter().flatten().all(|p| (-0.6..24.6).contains(&p.0) && (-0.6..24.6).contains(&p.1)), "{n} sai do quadro");
            quantos += 1;
        }
        assert_eq!(quantos, 7447);
        assert!(caminho("nao-existe").is_none() && caminho("").is_none() && caminho("zzzz").is_none());
    }
    #[test]
    fn caminhos() {
        assert_eq!(contornos("M1,2H3V4L1 4Z").unwrap(), [[(1.0, 2.0), (3.0, 2.0), (3.0, 4.0), (1.0, 4.0)]]);
        assert_eq!(contornos("m1 1l2-1.5.5 2z").unwrap(), [[(1.0, 1.0), (3.0, -0.5), (3.5, 1.5)]]);
        let circulo = contornos("M2 12A10 10 0 0 1 22 12A10 10 0 012 12Z").unwrap();
        assert!(circulo[0].iter().all(|p| ((p.0 - 12.0).hypot(p.1 - 12.0) - 10.0).abs() < 0.01));
        for ruim in ["", "5 5", "M1", "M1 1X2", "M1 1L2 2Z 3"] {
            assert!(contornos(ruim).is_none(), "{ruim}");
        }
    }
    fn item(id: &str, estado: &str, classe: &str, icone: &str) -> Entidade {
        Entidade::ler(&json!({ "entity_id": id, "state": estado, "attributes": { "device_class": classe, "icon": icone, "supported_features": 384 } })).unwrap()
    }
    #[test]
    fn a_ordem_e_a_do_home_assistant() {
        let paineis = [
            json!({ "views": [{ "cards": [
                { "entity": "light.a", "icon": "mdi:desk-lamp-off", "visibility": [{}] },
                { "entity": "light.a", "type": "tile" },
                { "entity": "switch.tv", "icon": "mdi:television" },
                { "entity": "sensor.x", "icon": "{{ modelo }}" },
            ] }] }),
            json!({ "cards": [{ "entity": "switch.tv", "icon": "mdi:cast" }] }),
        ];
        let tipos = json!({ "resources": {
            "light": { "_": { "default": "mdi:lightbulb", "state": { "off": "mdi:lightbulb-off" } } },
            "sensor": { "_": { "default": "mdi:eye" }, "battery": { "default": "mdi:battery-unknown", "range": { "0": "mdi:battery-alert", "20": "mdi:battery-20", "100": "mdi:battery" } } },
        } });
        let i = Icones::ler(&paineis, &tipos);
        assert_eq!(i.de(&item("light.a", "off", "", "")), "mdi:lightbulb-off", "um cartão condicional não conta");
        assert_eq!(i.de(&item("light.a", "on", "", "")), "mdi:lightbulb");
        assert_eq!(i.de(&item("switch.tv", "off", "", "mdi:fan")), "mdi:television", "o do painel vence");
        assert_eq!(i.de(&item("switch.b", "off", "", "mdi:fan")), "mdi:fan");
        assert_eq!(i.de(&item("sensor.x", "3", "nova", "phu:x")), "mdi:eye");
        assert_eq!(i.de(&item("sensor.b", "35", "battery", "")), "mdi:battery-20");
        assert_eq!(Icones::default().de(&item("light.a", "on", "", "")), "mdi:lightbulb", "antes de responderem");
    }
}
