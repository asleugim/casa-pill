//! Um vidro com o que está pintado nele, e como isso responde ao ponteiro e às mudanças. Os movimentos são os das ilhas do
//! Smooth, e correm no compositor do Windows. Entram medidas em pontos; aqui dentro são pixels.
use crate::rolo::subir;
use crate::tela::{pintar_painel, Item};
use smooth_compose::glass::{fade, go, zoom};
use smooth_compose::parts::{soft_edges, Frame};
use smooth_compose::play::bloom;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Painter};
use smooth_motion::{Motion, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::geom::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::{ContainerVisual, Visual};
use windows_numerics::{Vector2, Vector3};

const JA: Duration = Duration::ZERO;
/// Uma superfície não pode ter mais de 16.384 pixels: uma lista comprida é pintada em pedaços desta altura.
const PEDACO: f32 = 2048.0;
/// Quanto as pontas da lista se desfazem.
const SUAVE: f32 = 26.0;
/// Por quanto tempo o puxador aparece depois de rolar.
const VISLUMBRE: Duration = Duration::from_millis(900);

/// Como o que está pintado dá lugar ao novo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Troca {
    /// O mesmo, com outros valores: pinta por cima.
    NoLugar,
    /// Só uma parte é outra: o novo aparece sobre o antigo.
    Suave,
    /// Outra página: a antiga some e a nova chega.
    Pagina,
}
/// Onde a luz do ponteiro fica: o lugar, os cantos e se ele rola com a lista.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Luz {
    pub r: Rect,
    pub raio: f32,
    pub na_lista: bool,
}
/// O meio do painel, quando rola: a janela, quanto dá para descer e tudo o que há nele, ainda sem descer.
pub struct Meio<'a> {
    pub janela: Rect,
    pub fim: f32,
    pub itens: &'a [Item],
}

fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}
/// Entre vizinhos iguais, lado a lado ou um sobre o outro, a luz desliza; mais longe, ela aparece no lugar.
fn vizinhos(a: Rect, b: Rect) -> bool {
    let (dx, dy) = ((a.cx() - b.cx()).abs(), (a.cy() - b.cy()).abs());
    (a.w - b.w).abs() <= 1.0 && dx.min(dy) < 1.0 && dx.max(dy) < 1.6 * b.w.max(b.h)
}
fn acender(f: &Frame, r: Rect, raio: f32, m: &Motion) -> Result<()> {
    let mola = m.feedback().filter(|_| f.seen().is_some_and(|a| vizinhos(a, r)));
    f.go(r, raio, mola, m.content_in().mul_f32(0.6))
}
/// Some, mas espera um pouco: o ponteiro pode só estar a caminho do próximo.
fn apagar(f: &Frame, m: &Motion) -> Result<()> {
    let t = m.content_in().mul_f32(0.6);
    f.hide_after(t, t / 2)
}
/// Quanto o puxador ocupa e onde ele está, para uma janela e o quanto se desceu.
fn puxador(janela: Rect, fim: f32, desce: f32) -> (f32, f32) {
    let h = (janela.h * janela.h / (janela.h + fim)).max(28.0).min(janela.h);
    (janela.y + (janela.h - h) * (desce / fim.max(0.001)).clamp(0.0, 1.0), h)
}

struct Lista {
    corte: ContainerVisual,
    rolo: ContainerVisual,
    pedacos: Vec<Layer>,
    luz: Frame,
    barra: Frame,
    /// Quando o puxador some, e em quanto tempo.
    some: Cell<Option<(Instant, Duration)>>,
    janela: Rect,
    fim: f32,
    k: f32,
}
impl Lista {
    fn nova(gfx: &Rc<Gfx>, raiz: &ContainerVisual, m: &Meio, w: f32, k: f32, c: &Palette) -> Result<Lista> {
        let cria = || gfx.compositor.CreateContainerVisual();
        let j = px(m.janela, k);
        let total = ((m.janela.h + m.fim) * k).round();
        let (corte, rolo) = (cria()?, cria()?);
        corte.SetOffset(Vector3 { X: j.x, Y: j.y, Z: 0.0 })?;
        corte.SetSize(Vector2 { X: j.w, Y: j.h })?;
        corte.SetClip(&gfx.compositor.CreateInsetClip()?)?;
        corte.Children()?.InsertAtTop(&rolo)?;
        let mut pedacos = vec![];
        for n in 0..(total / PEDACO).ceil().max(1.0) as usize {
            let l = gfx.layer()?;
            l.visual.SetOffset(Vector3 { X: 0.0, Y: n as f32 * PEDACO, Z: 0.0 })?;
            // A máscara das pontas usa a pintura, que precisa existir antes.
            l.paint(w, PEDACO / k, k, |_| {})?;
            soft_edges(gfx, &l, &rolo.cast()?, n as f32 * PEDACO, j.h, total, SUAVE * k)?;
            rolo.Children()?.InsertAtTop(&l.visual)?;
            pedacos.push(l);
        }
        let luz = Frame::new(gfx, (j.w, total), 0.0, c.glow)?;
        rolo.Children()?.InsertAtTop(&luz.visual)?;
        let barra = Frame::new(gfx, (j.right(), j.bottom()), 0.0, c.faint)?;
        raiz.Children()?.InsertAtTop(&corte)?;
        raiz.Children()?.InsertAtTop(&barra.visual)?;
        Ok(Lista { corte, rolo, pedacos, luz, barra, some: Cell::new(None), janela: m.janela, fim: m.fim, k })
    }
    fn pintar(&self, itens: &[Item], w: f32, c: &Palette) -> Result<()> {
        let h = PEDACO / self.k;
        for (n, l) in self.pedacos.iter().enumerate() {
            let topo = n as f32 * h;
            // O que passa de um pedaço para o outro entra nos dois.
            let daqui: Vec<Item> = itens.iter().map(|i| subir(i.clone(), self.janela.y + topo)).filter(|i| i.r.y < h && i.r.bottom() > 0.0).collect();
            l.paint(w, h, self.k, |p| {
                p.clip(rect(0.0, 0.0, w, h));
                pintar_painel(p, &daqui, None, c);
                p.unclip();
            })?;
        }
        Ok(())
    }
    fn mostrar_barra(&self, desce: f32, segura: bool, mola: Option<Spring>, m: &Motion) -> Result<()> {
        let larga = if segura { 6.0 } else { 3.0 };
        let (y, h) = puxador(self.janela, self.fim, desce);
        self.barra.go(px(rect(self.janela.right() - 3.0 - larga, y, larga, h), self.k), larga / 2.0 * self.k, mola, m.content_in())?;
        // Pedir já para sumir mais tarde impediria que ele aparecesse; quem o apaga é `arrumar`.
        self.some.set((!segura).then(|| (Instant::now() + m.content_in() + VISLUMBRE, m.content_in())));
        Ok(())
    }
}

struct Pagina {
    raiz: ContainerVisual,
    tinta: Layer,
    luz: Frame,
    lista: Option<Lista>,
}
impl Pagina {
    fn nova(gfx: &Rc<Gfx>, vidro: &Glass, c: &Palette) -> Result<Pagina> {
        let raiz = gfx.compositor.CreateContainerVisual()?;
        let (tinta, luz) = (gfx.layer()?, Frame::new(gfx, (1.0, 1.0), 0.0, c.glow)?);
        raiz.Children()?.InsertAtTop(&tinta.visual)?;
        raiz.Children()?.InsertAtTop(&luz.visual)?;
        vidro.content.Children()?.InsertAtTop(&raiz)?;
        Ok(Pagina { raiz, tinta, luz, lista: None })
    }
    fn chegar(&self, m: &Motion, (ax, ay): (f32, f32)) -> Result<()> {
        let t = m.content_in();
        if t.is_zero() {
            return fade(&self.raiz, None, 1.0, JA, JA);
        }
        let s = self.raiz.Size()?;
        self.raiz.SetCenterPoint(Vector3 { X: s.X * ax, Y: s.Y * ay, Z: 0.0 })?;
        fade(&self.raiz, Some(0.0), 1.0, t, m.content_out() / 2)?;
        zoom(&self.raiz, Some(0.95), 1.0, t * 3)
    }
}

pub struct Peca {
    gfx: Rc<Gfx>,
    pub vidro: Glass,
    pagina: Pagina,
    /// O que ainda se vê sumindo: de onde sai, o quê e quando.
    indo: Vec<(ContainerVisual, Visual, Instant)>,
}
impl Peca {
    pub fn nova(gfx: &Rc<Gfx>, estilo: &GlassStyle, c: &Palette, ancora: (f32, f32)) -> Result<Peca> {
        let vidro = Glass::new(gfx, (1.0, 1.0))?;
        vidro.set_anchor(ancora.0, ancora.1)?;
        vidro.style(estilo, c)?;
        let pagina = Pagina::nova(gfx, &vidro, c)?;
        Ok(Peca { gfx: gfx.clone(), vidro, pagina, indo: vec![] })
    }
    /// Outras cores: o vidro e as luzes trocam já; a pintura, na próxima vez.
    pub fn vestir(&mut self, estilo: &GlassStyle, c: &Palette) -> Result<()> {
        self.vidro.style(estilo, c)?;
        self.pagina.luz.color(&self.gfx, c.glow)?;
        self.largar_lista()
    }
    /// A placa de vídeo foi trocada, e a pintura se perdeu.
    pub fn vencida(&self) -> bool {
        self.pagina.tinta.stale()
    }
    fn largar_lista(&mut self) -> Result<()> {
        let Some(l) = self.pagina.lista.take() else { return Ok(()) };
        let filhos = self.pagina.raiz.Children()?;
        filhos.Remove(&l.corte)?;
        filhos.Remove(&l.barra.visual)
    }

    pub fn pintar(&mut self, como: Troca, (w, h): (f32, f32), k: f32, m: &Motion, c: &Palette, desenho: impl FnOnce(&mut Painter)) -> Result<()> {
        let agora = Instant::now();
        let (entra, sai) = (m.content_in(), m.content_out());
        match como {
            Troca::Pagina => {
                let velha = std::mem::replace(&mut self.pagina, Pagina::nova(&self.gfx, &self.vidro, c)?);
                fade(&velha.raiz, None, 0.0, sai, JA)?;
                self.indo.push((self.vidro.content.clone(), velha.raiz.cast()?, agora + sai));
            }
            Troca::Suave if !entra.is_zero() => {
                let nova = self.gfx.layer()?;
                self.pagina.raiz.Children()?.InsertAbove(&nova.visual, &self.pagina.tinta.visual)?;
                let velha = std::mem::replace(&mut self.pagina.tinta, nova);
                fade(&self.pagina.tinta.visual, Some(0.0), 1.0, entra, JA)?;
                fade(&velha.visual, None, 0.0, entra, entra / 2)?;
                self.indo.push((self.pagina.raiz.clone(), velha.visual.cast()?, agora + entra * 3 / 2));
            }
            _ => {}
        }
        let g = &self.pagina;
        g.tinta.paint(w, h, k, desenho)?;
        let (pw, ph) = ((w * k).round(), (h * k).round());
        g.luz.visual.SetSize(Vector2 { X: pw, Y: ph })?;
        self.vidro.pin(&g.raiz, pw, ph)?;
        if como == Troca::Pagina {
            g.chegar(m, self.vidro.anchor())?;
        }
        Ok(())
    }
    /// Pinta o meio que rola, ou o tira. A pintura não muda ao rolar: ela é que anda.
    pub fn listar(&mut self, meio: Option<Meio>, w: f32, desce: f32, k: f32, m: &Motion, c: &Palette) -> Result<()> {
        let Some(meio) = meio else { return self.largar_lista() };
        if self.pagina.lista.as_ref().is_none_or(|l| (l.janela, l.fim, l.k) != (meio.janela, meio.fim, k)) {
            self.largar_lista()?;
            self.pagina.lista = Some(Lista::nova(&self.gfx, &self.pagina.raiz, &meio, w, k, c)?);
            self.rolar(desce, false, None, m)?;
        }
        self.pagina.lista.as_ref().map_or(Ok(()), |l| l.pintar(meio.itens, w, c))
    }
    /// Leva a lista até ali e mostra por um momento onde se está.
    pub fn rolar(&self, desce: f32, segura: bool, mola: Option<Spring>, m: &Motion) -> Result<()> {
        let Some(l) = &self.pagina.lista else { return Ok(()) };
        go(&l.rolo, h!("Offset.Y"), None, -(desce * l.k).round(), mola, JA)?;
        l.mostrar_barra(desce, segura, mola, m)
    }

    /// Leva a luz do ponteiro até um lugar, ou a apaga.
    pub fn iluminar(&self, onde: Option<Luz>, k: f32, m: &Motion) -> Result<()> {
        let lista = self.pagina.lista.as_ref().map(|l| &l.luz);
        for (f, na_lista) in [(Some(&self.pagina.luz), false), (lista, true)] {
            let Some(f) = f else { continue };
            match onde.filter(|l| l.na_lista == na_lista) {
                Some(l) => acender(f, px(l.r, k), l.raio * k, m)?,
                None => apagar(f, m)?,
            }
        }
        Ok(())
    }
    /// O que está sob o dedo cede, e a luz se espalha a partir do ponto, que é medido como `onde.r`.
    pub fn apertar(&mut self, onde: Luz, (x, y): (f32, f32), k: f32, m: &Motion, c: &Palette) -> Result<()> {
        let g = &self.pagina;
        let (dono, luz) = match &g.lista {
            Some(l) if onde.na_lista => (&l.rolo, &l.luz),
            _ => (&g.raiz, &g.luz),
        };
        luz.squeeze(2.0 * k, m.feedback())?;
        let t = m.bloom();
        if t.is_zero() {
            return Ok(());
        }
        let cor: Color = c.glow.alpha((c.glow.a * 3.2).min(0.5));
        let v = bloom(&self.gfx, px(onde.r, k), onde.raio * k, (x * k, y * k), cor, t)?;
        dono.Children()?.InsertBelow(&v, &luz.visual)?;
        self.indo.push((dono.clone(), v.cast()?, Instant::now() + t));
        Ok(())
    }
    pub fn soltar(&self, m: &Motion) -> Result<()> {
        [Some(&self.pagina.luz), self.pagina.lista.as_ref().map(|l| &l.luz)].into_iter().flatten().try_for_each(|f| f.squeeze(0.0, m.bounce()))
    }

    /// Sai de uma forma e cresce até outra. Se ainda estava se recolhendo, dá meia-volta de onde está.
    pub fn desdobrar(&self, de: smooth_compose::Shape, para: smooth_compose::Shape, m: &Motion) -> Result<()> {
        if self.vidro.leaving() {
            fade(&self.pagina.raiz, None, 1.0, m.content_in(), JA)?;
        } else {
            if !m.reduced {
                self.vidro.move_to(de, None)?;
            }
            self.pagina.chegar(m, self.vidro.anchor())?;
        }
        self.vidro.move_to(para, m.panel())?;
        self.vidro.fade_in(m.content_in())
    }
    pub fn recolher(&self, para: smooth_compose::Shape, m: &Motion) -> Result<()> {
        fade(&self.pagina.raiz, None, 0.0, m.content_out(), JA)?;
        self.vidro.move_to(para, m.retreat())?;
        self.vidro.fade_out(self.vidro.left(Instant::now()))
    }

    /// Tira o que acabou de sumir. Diz se ainda falta algo.
    pub fn arrumar(&mut self) -> bool {
        let agora = Instant::now();
        self.indo.retain(|(de, v, t)| {
            if agora >= *t {
                let _ = de.Children().and_then(|f| f.Remove(v));
            }
            agora < *t
        });
        let _ = self.vidro.tick(agora);
        if let Some(l) = &self.pagina.lista {
            if let Some((_, tempo)) = l.some.get().filter(|(t, _)| agora >= *t) {
                l.some.set(None);
                let _ = l.barra.hide(tempo);
            }
        }
        self.ocupada()
    }
    pub fn ocupada(&self) -> bool {
        !self.indo.is_empty() || self.vidro.leaving()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn a_luz_desliza_so_entre_vizinhos_iguais() {
        let a = rect(16.0, 100.0, 172.0, 62.0);
        assert!(vizinhos(a, a.offset(180.0, 0.0)) && vizinhos(a, a.offset(0.0, 70.0)));
        assert!(!vizinhos(a, a.offset(180.0, 70.0)), "na diagonal");
        assert!(!vizinhos(a, a.offset(0.0, 300.0)), "longe");
        assert!(!vizinhos(a, rect(196.0, 100.0, 82.0, 62.0)), "outro tamanho");
    }
    #[test]
    fn o_puxador_vai_de_uma_ponta_a_outra() {
        let j = rect(0.0, 50.0, 384.0, 400.0);
        let (y, h) = puxador(j, 400.0, 0.0);
        assert_eq!((y, h), (50.0, 200.0));
        assert_eq!(puxador(j, 400.0, 400.0), (250.0, 200.0));
        let (y, h) = puxador(j, 1e6, 1e6);
        assert_eq!((h, y + h), (28.0, 450.0));
    }
    #[test]
    fn pixels_inteiros_em_qualquer_escala() {
        for k in [1.0, 1.1, 1.25, 1.5, 1.75] {
            let r = px(rect(16.0, 33.3, 172.0, 61.7), k);
            assert!([r.x, r.y, r.w, r.h].iter().all(|v| v.fract() == 0.0), "{r:?}");
        }
    }
}
