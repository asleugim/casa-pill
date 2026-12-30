//! A rolagem do painel no modo Casa: o alto e o pé ficam, o meio anda. Só contas.
use crate::tela::{Ato, Desenho, Item, LARGURA};
use smooth_shapes::geom::{rect, Rect};

/// Da janela aos itens fixos, em cima e embaixo. É menos que o vão que `tela::montar` deixa ali (9 e 10), e a sobra é o
/// respiro do meio nas duas pontas da rolagem.
const FOLGA: f32 = 4.0;
/// A margem do painel, a mesma de tela.rs.
const PAD: f32 = 16.0;
/// O menor puxador que `tela::pintar_painel` desenha.
const PUXADOR: f32 = 28.0;

pub struct Rolo {
    pub itens: Vec<Item>,
    pub altura: f32,
    /// A faixa que rola, se há o que rolar.
    pub janela: Option<Rect>,
    /// Quanto dá para descer.
    pub fim: f32,
    /// Tudo o que há no meio, ainda sem descer; vazio se nada rola.
    pub meio: Vec<Item>,
}

/// Só o que rola cruza a janela: os fixos nunca a tocam, e o que fica todo fora é descartado.
pub fn cruza(r: Rect, janela: Rect) -> bool {
    r.y < janela.bottom() && r.bottom() > janela.y
}
pub fn subir(mut i: Item, dy: f32) -> Item {
    i.r.y -= dy;
    if let Desenho::Sensores { celulas, .. } = &mut i.d {
        celulas.iter_mut().for_each(|c| c.r.y -= dy);
    }
    i
}

/// `itens` e `altura` vêm de `tela::montar` no modo Casa; `max` é a maior altura permitida; `desce` é o quanto se rolou.
/// A tela de conectar não tem engrenagem nem link: volta como veio. Se entre os fixos não sobra lugar, o meio some.
pub fn enquadrar(itens: Vec<Item>, altura: f32, max: f32, desce: f32) -> Rolo {
    let da_casa = itens.len() >= 4 && matches!(itens[itens.len() - 1].d, Desenho::Link(_));
    if altura <= max || max.is_nan() || !da_casa {
        return Rolo { itens, altura, janela: None, fim: 0.0, meio: vec![] };
    }
    let max = max.max(0.0);
    // O que falta de altura é o que o pé sobe e também o que o meio tem para descer.
    let fim = altura - max;
    let pe = itens.len() - 2;
    let topo = itens[0].r.bottom().max(itens[1].r.bottom()) + FOLGA;
    let base = itens[pe].r.y.min(itens[pe + 1].r.y) - fim - FOLGA;
    let janela = Some(rect(0.0, topo, LARGURA, base - topo)).filter(|j| j.h > 0.0);
    // `max` e `min` em vez de `clamp`: assim um NaN vira zero.
    let desce = desce.max(0.0).min(fim);
    let meio = if janela.is_some() { itens[2..pe].to_vec() } else { vec![] };
    let andar = |(k, i): (usize, Item)| match k {
        0 | 1 => Some(i),
        k if k >= pe => Some(subir(i, fim)),
        _ => Some(subir(i, desce)).filter(|i| janela.is_some_and(|j| cruza(i.r, j))),
    };
    let mut itens: Vec<Item> = itens.into_iter().enumerate().filter_map(andar).collect();
    if let Some(j) = janela {
        let total = j.h + fim;
        itens.push(Item { r: rect(LARGURA - PAD + 3.0, j.y, 10.0, j.h), ato: Some(Ato::Rolar), d: Desenho::Trilho(desce / total, j.h / total) });
    }
    Rolo { itens, altura: max, janela, fim: if janela.is_some() { fim } else { 0.0 }, meio }
}

/// Se um ponto acerta o item: o que rola só conta dentro da janela.
pub fn acerta(i: &Item, janela: Option<Rect>, x: f32, y: f32) -> bool {
    i.r.contains(x, y) && janela.is_none_or(|j| !cruza(i.r, j) || j.contains(x, y))
}

/// A posição de `desce` ao arrastar a barra até `y`, que fica no meio do puxador.
pub fn arrastar(janela: Rect, fim: f32, y: f32) -> f32 {
    let puxador = (janela.h * janela.h / (janela.h + fim)).max(PUXADOR);
    ((y - janela.y - puxador / 2.0) / (janela.h - puxador).max(1.0) * fim).max(0.0).min(fim.max(0.0))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::casa::{Casa, Entidade, Painel, Tipo};
    use crate::cofre::Forma;
    use crate::escolha::Escolha;
    use crate::rede::Situacao;
    use crate::tela::{montar, Modo, Vista};
    use serde_json::json;

    /// O painel de uma casa com 4 luzes, 4 tomadas e `n` sensores em cômodos de 7.
    fn painel(n: usize, situacao: Situacao) -> (Vec<Item>, f32) {
        let mut c = Casa::default();
        let mut l = vec![];
        for i in 0..4 {
            l.push(json!({ "entity_id": format!("light.l{i}"), "state": "on", "attributes": { "friendly_name": format!("Luz {i}"), "brightness": 128, "color_mode": "hs", "hs_color": [200, 50], "supported_color_modes": ["hs", "color_temp"] } }));
            l.push(json!({ "entity_id": format!("switch.s{i}"), "state": "off", "attributes": { "device_class": "outlet" } }));
        }
        l.extend((0..n).map(|i| json!({ "entity_id": format!("sensor.t{i:03}"), "state": "21", "attributes": { "friendly_name": format!("Sensor {i}"), "device_class": "temperature" } })));
        c.trocar(&json!(l));
        let comodos: Vec<_> = (0..n.div_ceil(7)).map(|k| json!({ "area_id": format!("a{k}"), "name": format!("Cômodo {k}") })).collect();
        let fichas: Vec<_> = (0..n).map(|i| json!({ "ei": format!("sensor.t{i:03}"), "ai": format!("a{}", i / 7) })).collect();
        c.fichar(&json!(comodos), &json!([]), &json!({ "entities": fichas }));
        let de = |t: Tipo| -> Vec<Entidade> { c.todas.values().filter(|e| e.tipo == t).cloned().collect() };
        // Montado direto, porque `Casa::painel` pode limitar quantos entram.
        let painel = Painel { tvs: vec![], luzes: de(Tipo::Luz), tomadas: de(Tipo::Tomada), sensores: de(Tipo::Sensor) };
        assert_eq!(painel.sensores.len(), n);
        let resumo = c.resumo(&painel);
        montar(&Vista {
            casa: &c,
            painel: &painel,
            resumo: &resumo,
            situacao,
            forma: Forma::Resumo,
            sobre_pilula: false,
            modo: Modo::Casa,
            foco: None,
            cores: true,
            confirmando: None,
            favoritos: &[],
            rolagem: 0,
            escolha: &Escolha::default(),
            teclado: false,
            recado: "",
            entrada: &Default::default(),
            sumiu: false,
            confirmar: &[],
        })
    }
    const MAX: f32 = 600.0;
    fn sessenta(desce: f32) -> (Vec<Item>, Rolo) {
        let (itens, h) = painel(60, Situacao::Conectado);
        assert!(h > MAX * 1.5, "{h}");
        (itens.clone(), enquadrar(itens, h, MAX, desce))
    }
    fn fixo(i: &Item) -> bool {
        matches!(i.d, Desenho::Titulo(_) | Desenho::Icone(_) | Desenho::Rodape(..) | Desenho::Link(_))
    }
    /// Onde `pintar_painel` põe o meio do puxador.
    fn meio_do_puxador(r: &Rolo) -> f32 {
        let i = r.itens.last().unwrap();
        let Desenho::Trilho(de, n) = i.d else { panic!("{i:?}") };
        let h = (i.r.h * n).max(28.0);
        i.r.y + (i.r.h - h) * (de / (1.0 - n).max(0.001)).min(1.0) + h / 2.0
    }

    #[test]
    fn o_que_cabe_fica_igual() {
        let (itens, h) = painel(3, Situacao::Conectado);
        for max in [h, h + 1.0, f32::INFINITY, f32::NAN] {
            let r = enquadrar(itens.clone(), h, max, 50.0);
            assert_eq!((&r.itens, r.altura, r.janela, r.fim), (&itens, h, None, 0.0));
        }
    }
    #[test]
    fn a_tela_de_conectar_nao_rola() {
        let (itens, h) = painel(3, Situacao::SemAcesso);
        let r = enquadrar(itens.clone(), h, 100.0, 50.0);
        assert_eq!((r.itens, r.altura, r.janela), (itens, h, None));
    }
    #[test]
    fn o_alto_e_o_pe_ficam_e_a_janela_nao_os_toca() {
        let fim = sessenta(0.0).1.fim;
        for desce in [0.0, 1.0, fim / 3.0, fim / 2.0, fim - 1.0, fim] {
            let (antes, r) = sessenta(desce);
            let (j, n) = (r.janela.unwrap(), antes.len());
            assert_eq!(r.altura, MAX);
            assert_eq!((j.x, j.w), (0.0, LARGURA));
            let fixos: Vec<_> = r.itens.iter().filter(|i| fixo(i)).cloned().collect();
            assert_eq!(fixos, [antes[0].clone(), antes[1].clone(), subir(antes[n - 2].clone(), fim), subir(antes[n - 1].clone(), fim)]);
            for i in &r.itens {
                assert_eq!(cruza(i.r, j), !fixo(i), "{i:?} em {j:?}");
                assert!(!fixo(i) || i.r.bottom() < j.y || i.r.y > j.bottom(), "{i:?} toca {j:?}");
            }
            // Do pé à borda do painel há o mesmo que antes.
            assert!((r.altura - fixos[3].r.bottom() - 12.0).abs() < 0.01);
        }
    }
    #[test]
    fn do_comeco_ao_fim() {
        let (antes, r) = sessenta(0.0);
        let j = r.janela.unwrap();
        assert_eq!(r.itens[2], antes[2]);
        assert!(antes[2].r.y > j.y);
        assert!(r.itens.len() < antes.len(), "nada foi descartado");
        let ultimo = &antes[antes.len() - 3];
        assert!(!r.itens.contains(ultimo));

        let (_, r) = sessenta(r.fim / 2.0);
        assert!(!r.itens.iter().any(|i| i.d == antes[2].d));

        let (_, r) = sessenta(r.fim);
        let visto = &r.itens[r.itens.len() - 4];
        assert_eq!(visto, &subir(ultimo.clone(), r.fim));
        let sobra = j.bottom() - visto.r.bottom();
        assert!((2.0..=12.0).contains(&sobra) && visto.r.y > j.y, "{visto:?} em {j:?}");
        // O meio inteiro, para pintar uma vez só.
        assert_eq!(r.meio, antes[2..antes.len() - 2]);
        // Além do fim é o fim.
        assert_eq!(sessenta(r.fim + 500.0).1.itens, r.itens);
    }
    #[test]
    fn as_celulas_andam_com_o_cartao() {
        let (antes, r) = sessenta(300.0);
        let cartoes: Vec<_> = r.itens.iter().filter(|i| matches!(i.d, Desenho::Sensores { .. })).collect();
        assert!(!cartoes.is_empty());
        for c in cartoes {
            let Desenho::Sensores { titulo, celulas } = &c.d else { unreachable!() };
            let (r0, antigas) = antes
                .iter()
                .find_map(|i| match &i.d {
                    Desenho::Sensores { titulo: t, celulas } if t == titulo => Some((i.r, celulas)),
                    _ => None,
                })
                .unwrap();
            assert_eq!(c.r, r0.offset(0.0, -300.0));
            assert_eq!(celulas.len(), antigas.len());
            assert!(celulas.iter().zip(antigas).all(|(a, b)| a.r == b.r.offset(0.0, -300.0)));
        }
    }
    #[test]
    fn o_meio_so_se_acerta_dentro_da_janela() {
        let fim = sessenta(0.0).1.fim;
        let mut cortados = 0;
        for passo in 0..=40 {
            let r = sessenta(fim * passo as f32 / 40.0).1;
            let j = r.janela.unwrap();
            for i in &r.itens {
                cortados += (!fixo(i) && (i.r.y < j.y || i.r.bottom() > j.bottom())) as usize;
                for y in 0..MAX as i32 {
                    let (x, y) = (i.r.cx(), y as f32 + 0.5);
                    assert_eq!(acerta(i, r.janela, x, y), i.r.contains(x, y) && (fixo(i) || j.contains(x, y)), "{i:?} em {y}");
                }
                assert!(!acerta(i, r.janela, i.r.right() + 1.0, i.r.cy()));
            }
        }
        assert!(cortados > 0, "nenhum item ficou pela metade");
        let (itens, _) = painel(3, Situacao::Conectado);
        assert!(itens.iter().all(|i| acerta(i, None, i.r.cx(), i.r.cy())));
    }
    #[test]
    fn a_barra_vai_e_volta() {
        let r = sessenta(0.0).1;
        let (j, fim) = (r.janela.unwrap(), r.fim);
        let barra = r.itens.last().unwrap();
        assert_eq!((barra.ato.as_ref(), barra.r.y, barra.r.h), (Some(&Ato::Rolar), j.y, j.h));
        assert!(barra.r.x >= LARGURA - PAD + 2.0 && barra.r.right() <= LARGURA - 2.0);
        for parte in [0.0, 0.1, 0.5, 0.9, 1.0] {
            let desce = fim * parte;
            let volta = arrastar(j, fim, meio_do_puxador(&sessenta(desce).1));
            assert!((volta - desce).abs() < 0.1, "{desce} virou {volta}");
        }
        assert_eq!((arrastar(j, fim, -99.0), arrastar(j, fim, 9999.0)), (0.0, fim));
        // Com muito a rolar, o puxador para de encolher.
        let j = rect(0.0, 50.0, LARGURA, 100.0);
        assert_eq!([64.0, 100.0, 136.0].map(|y| arrastar(j, 5000.0, y)), [0.0, 2500.0, 5000.0]);
    }
    #[test]
    fn numeros_ruins_nao_derrubam() {
        let (itens, h) = painel(60, Situacao::Conectado);
        for max in [f32::NEG_INFINITY, -5.0, 0.0, 40.0, 93.0, 94.0, 100.0, 130.0, h - 0.01] {
            for desce in [f32::NAN, -9.0, 0.0, 70.0, f32::INFINITY] {
                let r = enquadrar(itens.clone(), h, max, desce);
                assert_eq!(r.altura, max.max(0.0));
                assert!(r.fim >= 0.0 && r.itens.iter().all(|i| i.r.y.is_finite()));
                assert!(r.janela.is_some() || (r.itens.iter().all(fixo) && r.fim == 0.0));
                for y in [f32::NAN, -1.0, 60.0, f32::INFINITY] {
                    let para = arrastar(r.janela.unwrap_or_default(), r.fim, y);
                    assert!((0.0..=r.fim).contains(&para), "{para}");
                }
            }
        }
        for ruim in [f32::NAN, -9.0] {
            assert_eq!(sessenta(ruim).1.itens, sessenta(0.0).1.itens);
        }
        assert_eq!(enquadrar(vec![], 100.0, 50.0, 0.0).itens, []);
    }
}
