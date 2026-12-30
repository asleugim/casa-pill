//! Onde a pílula cabe, a partir das ilhas do Smooth. Só contas.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caixa {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Caixa {
    pub fn direita(&self) -> i32 {
        self.x + self.w
    }
    pub fn base(&self) -> i32 {
        self.y + self.h
    }
}

/// A borda direita da pílula, o meio da altura e o espaço que há até a borda da tela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lugar {
    pub direita: i32,
    pub meio: i32,
    pub livre: i32,
}

/// Espaço entre ilhas no Smooth, em pontos.
pub const VAO: f32 = 8.0;

/// `ilhas` são os grupos que o Smooth anuncia. A fileira do meio é a que contém a pílula dele: a partir dela, vai-se para a
/// esquerda enquanto as ilhas se encostam. Um painel aberto a partir de uma ilha também é um grupo e entra na conta.
pub fn achar(ilhas: &[Caixa], tela: Caixa, escala: f32) -> Option<Lugar> {
    let px = |v: f32| (v * escala).round() as i32;
    let embaixo: Vec<Caixa> = ilhas.iter().copied().filter(|c| c.w > 0 && c.h > 0 && c.base() > tela.base() - px(72.0) && c.x >= tela.x && c.direita() <= tela.direita()).collect();
    // A fileira do meio é a que passa pelo centro da tela, ou a mais próxima dele.
    let centro = tela.x + tela.w / 2;
    let longe = |c: &Caixa| (c.x - centro).max(centro - c.direita()).max(0);
    let mut ponta = *embaixo.iter().min_by_key(|c| longe(c))?;
    let mut meio = ponta;
    while let Some(c) = embaixo.iter().filter(|c| c.x < ponta.x && c.direita() >= ponta.x - px(VAO * 2.0)).min_by_key(|c| c.x) {
        ponta = *c;
        if c.h < meio.h {
            meio = *c;
        }
    }
    if meio.h > px(80.0) {
        return None;
    }
    // Ilhas presas na ponta esquerda da tela diminuem o espaço.
    let limite = embaixo.iter().filter(|c| c.direita() < ponta.x).map(|c| c.direita() + px(VAO)).max().unwrap_or(tela.x + px(VAO));
    let direita = ponta.x - px(VAO);
    Some(Lugar { direita, meio: meio.y + meio.h / 2, livre: direita - limite })
}

#[cfg(test)]
mod testes {
    use super::*;
    const TELA: Caixa = Caixa { x: 0, y: 0, w: 2560, h: 1440 };
    fn c(x: i32, y: i32, w: i32, h: i32) -> Caixa {
        Caixa { x, y, w, h }
    }
    /// As posições lidas de uma barra de verdade, do Smooth 0.7.1.
    fn barra() -> Vec<Caixa> {
        vec![
            c(382, 1391, 93, 40),
            c(483, 1391, 83, 40),
            c(574, 1391, 83, 40),
            c(665, 1391, 83, 40),
            c(756, 1388, 165, 46),
            c(929, 1391, 724, 40),
            c(1661, 1391, 228, 40),
            c(1897, 1391, 70, 40),
            c(1975, 1391, 204, 40),
            c(2464, 1391, 42, 40),
            c(2514, 1391, 40, 40),
        ]
    }
    #[test]
    fn encosta_em_discos() {
        assert_eq!(achar(&barra(), TELA, 1.0), Some(Lugar { direita: 374, meio: 1411, livre: 366 }));
    }
    #[test]
    fn respeita_ilhas_presas_na_esquerda() {
        let mut b = barra();
        b.push(c(8, 1391, 100, 40));
        assert_eq!(achar(&b, TELA, 1.0).unwrap().livre, 374 - 116);
    }
    #[test]
    fn acompanha_um_painel_que_cresceu() {
        let mut b = barra();
        b[0] = c(200, 1000, 300, 431);
        b.remove(1);
        b.insert(1, c(508, 1391, 60, 40));
        assert_eq!(achar(&b, TELA, 1.0).unwrap().direita, 192);
    }
    #[test]
    fn outra_tela_e_escala() {
        let tela = c(-1920, 0, 1920, 1080);
        let b = [c(-1200, 1020, 60, 50), c(-1130, 1020, 400, 50)];
        assert_eq!(achar(&b, tela, 1.25), Some(Lugar { direita: -1210, meio: 1045, livre: 700 }));
    }
    #[test]
    fn sem_barra_nao_ha_lugar() {
        assert_eq!(achar(&[], TELA, 1.0), None);
        assert_eq!(achar(&[c(10, 10, 300, 300)], TELA, 1.0), None);
        assert_eq!(achar(&[c(900, 400, 700, 1030)], TELA, 1.0), None, "só um painel aberto");
    }
}
