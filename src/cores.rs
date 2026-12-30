//! As contas de cor das lâmpadas.

/// Matiz de 0 a 359 e saturação de 0 a 100, no brilho máximo.
pub fn viva(matiz: u16, saturacao: u8) -> [u8; 3] {
    let s = saturacao.min(100) as f32 / 100.0;
    let canal = |n: f32| {
        let k = (n + matiz as f32 / 60.0) % 6.0;
        ((1.0 - s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    [canal(5.0), canal(3.0), canal(1.0)]
}
/// A cor aproximada de um branco, de quente a frio (a conta de Tanner Helland).
pub fn branco(kelvin: u16) -> [u8; 3] {
    let t = kelvin.clamp(1000, 12000) as f32 / 100.0;
    let certo = |v: f32| v.clamp(0.0, 255.0).round() as u8;
    let r = if t <= 66.0 { 255.0 } else { 329.7 * (t - 60.0).powf(-0.1332) };
    let g = if t <= 66.0 { 99.47 * t.ln() - 161.12 } else { 288.12 * (t - 60.0).powf(-0.0755) };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.52 * (t - 10.0).ln() - 305.04
    };
    [certo(r), certo(g), certo(b)]
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn cores_conhecidas() {
        for (m, s, c) in
            [(0, 100, [255, 0, 0]), (60, 100, [255, 255, 0]), (120, 100, [0, 255, 0]), (240, 100, [0, 0, 255]), (300, 100, [255, 0, 255]), (200, 0, [255, 255, 255]), (0, 50, [255, 128, 128])]
        {
            assert_eq!(viva(m, s), c, "{m} {s}");
        }
        let (quente, frio) = (branco(2700), branco(6500));
        assert!(quente[0] == 255 && quente[2] < 110 && frio.iter().all(|c| *c > 245), "{quente:?} {frio:?}");
    }
}
