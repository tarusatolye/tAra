//! Türkçe harf katlama ve joker eşleme.

/// Büyük/küçük harfi ve Türkçe harf farkını siler: İ/I/ı/i → i, ç→c, ğ→g, ö→o, ş→s, ü→u.
pub fn katla(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'İ' | 'I' | 'ı' | 'i' => o.push('i'),
            'Ç' | 'ç' => o.push('c'),
            'Ğ' | 'ğ' => o.push('g'),
            'Ö' | 'ö' => o.push('o'),
            'Ş' | 'ş' => o.push('s'),
            'Ü' | 'ü' => o.push('u'),
            c if c.is_ascii() => o.push(c.to_ascii_lowercase()),
            c => o.extend(c.to_lowercase()),
        }
    }
    o
}

/// `*` ve `?` içeren desenle tüm metni eşler (küçük harfe çevrilmiş girdi beklenir).
pub fn joker_eslesir(desen: &str, metin: &str) -> bool {
    let d: Vec<char> = desen.chars().collect();
    let m: Vec<char> = metin.chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    let (mut yildiz, mut isaret) = (None::<usize>, 0usize);
    while j < m.len() {
        if i < d.len() && (d[i] == '?' || d[i] == m[j]) {
            i += 1;
            j += 1;
        } else if i < d.len() && d[i] == '*' {
            yildiz = Some(i);
            isaret = j;
            i += 1;
        } else if let Some(y) = yildiz {
            i = y + 1;
            isaret += 1;
            j = isaret;
        } else {
            return false;
        }
    }
    while i < d.len() && d[i] == '*' {
        i += 1;
    }
    i == d.len()
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn katlama() {
        assert_eq!(katla("IŞIK Çiğ ÖĞÜT İzmir"), "isik cig ogut izmir");
        assert_eq!(katla("ılık"), katla("ILIK"));
    }

    #[test]
    fn joker() {
        assert!(joker_eslesir("*.pdf", "rapor.pdf"));
        assert!(joker_eslesir("ra?or*", "rapor-1.pdf"));
        assert!(!joker_eslesir("*.pdf", "rapor.pdfx"));
        assert!(joker_eslesir("*", ""));
    }
}
