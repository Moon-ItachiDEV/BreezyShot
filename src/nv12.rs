//! Couleurs de l'écran vers celles de la vidéo : NV12, BT.709, plage réduite.

/// `src` : lignes BGRA de `pas` octets. `y` et `uv` : plans de `l` octets par ligne.
/// `l` et `h` sont pairs.
pub fn de_bgra(src: &[u8], pas: usize, l: usize, h: usize, sortie: &mut [u8]) {
    let (py, puv) = sortie.split_at_mut(l * h);
    let fils = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .clamp(1, 6);
    let bandes = if l * h < 400_000 { 1 } else { fils };
    // Un nombre pair de lignes par bande : chaque couleur couvre deux lignes.
    let n = (h / 2).div_ceil(bandes) * 2;
    std::thread::scope(|s| {
        for (i, (y, uv)) in py
            .chunks_mut(n * l)
            .zip(puv.chunks_mut(n / 2 * l))
            .enumerate()
        {
            let src = &src[i * n * pas..];
            let mut f = move || bande(src, pas, l, y, uv);
            if bandes == 1 {
                f();
            } else {
                s.spawn(f);
            }
        }
    });
}

fn bande(src: &[u8], pas: usize, l: usize, y: &mut [u8], uv: &mut [u8]) {
    for (n, (y, uv)) in y.chunks_mut(2 * l).zip(uv.chunks_mut(l)).enumerate() {
        let a = &src[2 * n * pas..][..l * 4];
        let b = &src[(2 * n + 1) * pas..][..l * 4];
        let (ya, yb) = y.split_at_mut(l);
        clarte(a, ya);
        clarte(b, yb);
        for ((c, p), q) in uv
            .chunks_exact_mut(2)
            .zip(a.chunks_exact(8))
            .zip(b.chunks_exact(8))
        {
            // Moyenne des quatre pixels, gardée ×4.
            let m = |k: usize| p[k] as i32 + p[k + 4] as i32 + q[k] as i32 + q[k + 4] as i32;
            let (b, g, r) = (m(0), m(1), m(2));
            c[0] = ((-26 * r - 86 * g + 112 * b + 131_584) >> 10) as u8;
            c[1] = ((112 * r - 102 * g - 10 * b + 131_584) >> 10) as u8;
        }
    }
}

fn clarte(src: &[u8], y: &mut [u8]) {
    for (v, p) in y.iter_mut().zip(src.chunks_exact(4)) {
        *v = ((16 * p[0] as u32 + 157 * p[1] as u32 + 47 * p[2] as u32 + 4224) >> 8) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blanc_noir_et_couleurs() {
        let essai = |bgr: [u8; 3]| {
            let src: Vec<u8> = [bgr[0], bgr[1], bgr[2], 255].repeat(8 * 4);
            let mut o = vec![0; 8 * 4 * 3 / 2];
            de_bgra(&src, 32, 8, 4, &mut o);
            (o[0], o[32], o[33])
        };
        assert_eq!(essai([255, 255, 255]), (235, 128, 128));
        assert_eq!(essai([0, 0, 0]), (16, 128, 128));
        let (y, u, v) = essai([0, 0, 255]);
        assert!(
            (60..=66).contains(&y) && (100..=104).contains(&u) && v >= 238,
            "{y} {u} {v}"
        );
    }

    #[test]
    fn les_bandes_se_rejoignent() {
        let (l, h) = (1280, 722);
        let src: Vec<u8> = (0..l * h)
            .flat_map(|i| [(i % 251) as u8, (i / l % 255) as u8, 90, 255])
            .collect();
        let mut a = vec![0; l * h * 3 / 2];
        de_bgra(&src, l * 4, l, h, &mut a);
        let (mut y, mut uv) = (vec![0; l * h], vec![0; l * h / 2]);
        bande(&src, l * 4, l, &mut y, &mut uv);
        assert!(a[..l * h] == y[..] && a[l * h..] == uv[..]);
    }
}
