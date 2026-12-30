//! O segundo clique antes de desligar o que não pode cair por engano.
use std::time::{Duration, Instant};

/// Quanto a pergunta fica na tela.
const VALE: Duration = Duration::from_secs(5);
/// Antes disto é um clique duplo, não uma resposta.
const CEDO: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resposta {
    Fazer,
    Perguntar,
    Ignorar,
}
#[derive(Default)]
pub struct Confirma(Option<(String, Instant)>);
impl Confirma {
    /// Um clique para desligar algo que pede confirmação.
    pub fn clique(&mut self, id: &str, agora: Instant) -> Resposta {
        self.vencer(agora);
        match &self.0 {
            Some((x, t)) if x == id && agora.duration_since(*t) < CEDO => Resposta::Ignorar,
            Some((x, _)) if x == id => {
                self.0 = None;
                Resposta::Fazer
            }
            _ => {
                self.0 = Some((id.into(), agora));
                Resposta::Perguntar
            }
        }
    }
    /// Quem espera a resposta.
    pub fn de(&self) -> Option<&str> {
        self.0.as_ref().map(|x| x.0.as_str())
    }
    /// Diz se havia uma pergunta e ela passou da hora.
    pub fn vencer(&mut self, agora: Instant) -> bool {
        self.0.take_if(|x| agora.duration_since(x.1) > VALE).is_some()
    }
    pub fn largar(&mut self) -> bool {
        self.0.take().is_some()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use Resposta::*;

    #[test]
    fn so_o_segundo_clique_desliga() {
        let (t, ms) = (Instant::now(), Duration::from_millis);
        let mut c = Confirma::default();
        assert_eq!(c.clique("a", t), Perguntar);
        assert_eq!(c.de(), Some("a"));
        assert_eq!(c.clique("a", t + ms(200)), Ignorar, "um clique duplo não vale por dois");
        assert_eq!(c.clique("a", t + ms(900)), Fazer);
        assert_eq!(c.clique("a", t + ms(1800)), Perguntar, "a próxima vez pergunta de novo");
    }
    #[test]
    fn a_pergunta_vence_e_nao_passa_para_outro() {
        let (t, s) = (Instant::now(), Duration::from_secs);
        let mut c = Confirma::default();
        c.clique("a", t);
        assert_eq!(c.clique("b", t + s(1)), Perguntar);
        assert_eq!(c.clique("a", t + s(2)), Perguntar);
        assert!(!c.vencer(t + s(6)) && c.vencer(t + s(8)) && c.de().is_none());
        c.clique("a", t);
        assert_eq!(c.clique("a", t + s(9)), Perguntar, "tarde demais");
        assert!(c.largar() && !c.largar());
    }
}
