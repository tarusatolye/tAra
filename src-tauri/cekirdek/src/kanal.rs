//! Yerel sorgu kanalının dili: tek satır JSON istek, tek satır JSON yanıt.
//! Taşıma (Windows adlandırılmış borusu) uygulama tarafındadır; burası her sistemde sınanır.
use crate::sorgu::{Sonuc, Sorgu, SorguCevabi};
use serde::{Deserialize, Serialize};

pub const SURUM: u32 = 1;
/// İstek satırının en büyük boyu (bayt).
pub const AZAMI_ISTEK: usize = 4096;
const AZAMI_SONUC: usize = 50;
const ILK_SONUC: usize = 20;

#[derive(Deserialize)]
struct Istek {
    surum: u32,
    /// ara | goster
    islem: String,
    #[serde(default)]
    metin: String,
    #[serde(default)]
    sinir: usize,
}

#[derive(Serialize)]
struct Yanit {
    surum: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    toplam: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sonuclar: Option<Vec<Sonuc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hata: Option<String>,
}

fn yaz(toplam: Option<usize>, sonuclar: Option<Vec<Sonuc>>, hata: Option<&str>) -> String {
    let y = Yanit { surum: SURUM, toplam, sonuclar, hata: hata.map(str::to_string) };
    let mut s = serde_json::to_string(&y).unwrap_or_else(|_| format!("{{\"surum\":{SURUM},\"hata\":\"ic\"}}"));
    s.push('\n');
    s
}

/// Bir isteği yanıtlar. Yalnız okur: `ara` indekse bakar, `goster` pencereyi o aramayla öne getirir.
/// En yeni dosya önce gelir; dışarıya az sayıda sonuç gittiği için ad sırası yararsız kalırdı.
pub fn yanitla(satir: &[u8], ara: impl FnOnce(&Sorgu) -> Result<SorguCevabi, String>, goster: impl FnOnce(&str)) -> String {
    let istek: Istek = match serde_json::from_slice(satir) {
        Ok(i) => i,
        Err(_) => return yaz(None, None, Some("istek")),
    };
    if istek.surum != SURUM {
        return yaz(None, None, Some("surum"));
    }
    let metin = istek.metin.trim();
    match istek.islem.as_str() {
        "ara" if metin.is_empty() => yaz(Some(0), Some(vec![]), None),
        "ara" => {
            let s = Sorgu {
                metin: metin.to_string(),
                sirala: "tarih".into(),
                azalan: true,
                sinir: if istek.sinir == 0 { ILK_SONUC } else { istek.sinir.min(AZAMI_SONUC) },
                ..Default::default()
            };
            match ara(&s) {
                Ok(c) => yaz(Some(c.toplam), Some(c.sonuclar), None),
                Err(_) => yaz(None, None, Some("arama")),
            }
        }
        "goster" => {
            goster(metin);
            yaz(None, None, None)
        }
        _ => yaz(None, None, Some("islem")),
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::indeks::Indeks;
    use std::cell::RefCell;
    use std::path::Path;

    fn indeks() -> Indeks {
        let mut i = Indeks::default();
        let kok = i.kok_ekle(Path::new("/k"));
        i.ekle("Örnek Konut eski.dwg", kok, 10, 100, false);
        i.ekle("ornek konut yeni.dwg", kok, 10, 200, false);
        i.ekle("baska.pdf", kok, 10, 300, false);
        i
    }

    fn sor(s: &str) -> serde_json::Value {
        let i = indeks();
        let y = yanitla(s.as_bytes(), |q| i.ara(q), |_| panic!("pencere açılmamalı"));
        assert!(y.ends_with('\n') && y.matches('\n').count() == 1);
        serde_json::from_str(&y).unwrap()
    }

    #[test]
    fn arama_en_yeni_once() {
        let y = sor(r#"{"surum":1,"islem":"ara","metin":" ÖRNEK konut ","sinir":10}"#);
        assert_eq!(y["toplam"], 2);
        assert_eq!(y["sonuclar"][0]["ad"], "ornek konut yeni.dwg");
        assert_eq!(y["sonuclar"][1]["ad"], "Örnek Konut eski.dwg");
        assert!(y["sonuclar"][0]["klasorYolu"].is_string() && y.get("hata").is_none());
    }

    #[test]
    fn sinir_uygulanir() {
        let y = sor(r#"{"surum":1,"islem":"ara","metin":"ornek","sinir":1}"#);
        assert_eq!((y["toplam"].as_u64(), y["sonuclar"].as_array().unwrap().len()), (Some(2), 1));
        for (s, n) in [(r#"{"surum":1,"islem":"ara","metin":"a","sinir":999999}"#, 50), (r#"{"surum":1,"islem":"ara","metin":"a"}"#, 20)] {
            yanitla(s.as_bytes(), |q| { assert_eq!(q.sinir, n); Err("x".into()) }, |_| ());
        }
    }

    #[test]
    fn bos_arama_her_seyi_dokmez() {
        assert_eq!(sor(r#"{"surum":1,"islem":"ara","metin":"  "}"#)["toplam"], 0);
    }

    #[test]
    fn gecersiz_istekler() {
        for (s, h) in [("", "istek"), ("{", "istek"), ("[]", "istek"), (r#"{"surum":2,"islem":"ara"}"#, "surum"), (r#"{"surum":1,"islem":"sil","metin":"a"}"#, "islem")] {
            assert_eq!(sor(s)["hata"], h, "{s}");
        }
        let y = yanitla(&[0xff, 0xfe], |_| unreachable!(), |_| unreachable!());
        assert!(y.contains("istek"));
    }

    #[test]
    fn goster_metni_iletir() {
        let g = RefCell::new(String::new());
        let y = yanitla(r#"{"surum":1,"islem":"goster","metin":"şantiye"}"#.as_bytes(), |_| unreachable!(), |m| *g.borrow_mut() = m.into());
        assert_eq!((g.into_inner().as_str(), y.as_str()), ("şantiye", "{\"surum\":1}\n"));
    }
}
