//! Yerel sorgu kanalının dili: tek satır JSON istek, tek satır JSON yanıt.
//! Taşıma (Windows adlandırılmış borusu) uygulama tarafındadır; burası her sistemde sınanır.
use crate::sorgu::{parcala, Sonuc, Sorgu, SorguCevabi};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

pub const SURUM: u32 = 1;
/// İstek satırının en büyük boyu (bayt).
pub const AZAMI_ISTEK: usize = 4096;
/// Her terim bütün indeksi bir kez tarar; sınırsız terim bütün çekirdekleri uzun süre tutar.
const AZAMI_METIN: usize = 256;
const AZAMI_TERIM: usize = 8;
const KAPI_BEKLEME: Duration = Duration::from_secs(1);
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

/// Okunamayan ya da yarım kalan isteğin yanıtı.
pub fn gecersiz() -> String {
    yaz(None, None, Some("istek"))
}

/// Kanaldan aynı anda tek arama yapılır; sıra bu sürede gelmezse None.
fn sira_bekle(kapi: &Mutex<()>, sure: Duration) -> Option<MutexGuard<'_, ()>> {
    let son = Instant::now() + sure;
    loop {
        match kapi.try_lock() {
            Ok(k) => return Some(k),
            Err(TryLockError::Poisoned(k)) => return Some(k.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() >= son => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

/// Bir isteği yanıtlar. Yalnız okur: `ara` indekse bakar, `goster` pencereyi o aramayla öne getirir.
/// En yeni dosya önce gelir; dışarıya az sayıda sonuç gittiği için ad sırası yararsız kalırdı.
pub fn yanitla(satir: &[u8], kapi: &Mutex<()>, ara: impl FnOnce(&Sorgu) -> Result<SorguCevabi, String>, goster: impl FnOnce(&str)) -> String {
    let istek: Istek = match serde_json::from_slice(satir) {
        Ok(i) => i,
        Err(_) => return gecersiz(),
    };
    if istek.surum != SURUM {
        return yaz(None, None, Some("surum"));
    }
    let metin = istek.metin.trim();
    if metin.chars().count() > AZAMI_METIN || parcala(metin).len() > AZAMI_TERIM {
        return gecersiz();
    }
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
            let Some(_sira) = sira_bekle(kapi, KAPI_BEKLEME) else { return yaz(None, None, Some("mesgul")) };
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
        let y = yanitla(s.as_bytes(), &Mutex::new(()), |q| i.ara(q), |_| panic!("pencere açılmamalı"));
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
            yanitla(s.as_bytes(), &Mutex::new(()), |q| { assert_eq!(q.sinir, n); Err("x".into()) }, |_| ());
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
        let y = yanitla(&[0xff, 0xfe], &Mutex::new(()), |_| unreachable!(), |_| unreachable!());
        assert!(y.contains("istek"));
    }

    #[test]
    fn metin_ve_terim_siniri() {
        let istek = |islem: &str, metin: &str| serde_json::json!({"surum": 1, "islem": islem, "metin": metin}).to_string();
        for (metin, gecer) in [("a ".repeat(8), true), ("a ".repeat(9), false), ("\\ ".repeat(9), false), ("ş".repeat(256), true), ("ş".repeat(257), false)] {
            assert_eq!(sor(&istek("ara", &metin)).get("hata").is_none(), gecer, "{metin}");
            let mut acildi = false;
            yanitla(istek("goster", &metin).as_bytes(), &Mutex::new(()), |_| unreachable!(), |_| acildi = true);
            assert_eq!(acildi, gecer, "{metin}");
        }
    }

    #[test]
    fn ayni_anda_tek_arama() {
        let (kapi, s) = (Mutex::new(()), br#"{"surum":1,"islem":"ara","metin":"a"}"#);
        let tutulan = kapi.lock().unwrap();
        assert!(yanitla(s, &kapi, |_| unreachable!(), |_| ()).contains("mesgul"));
        // Sıra beklerken boşalırsa arama yapılır.
        std::thread::scope(|k| {
            let b = k.spawn(|| yanitla(s, &kapi, |_| Ok(SorguCevabi { toplam: 0, sonuclar: vec![] }), |_| ()));
            std::thread::sleep(Duration::from_millis(50));
            drop(tutulan);
            assert!(b.join().unwrap().contains("\"toplam\":0"));
        });
    }

    #[test]
    fn goster_metni_iletir() {
        let g = RefCell::new(String::new());
        let y = yanitla(r#"{"surum":1,"islem":"goster","metin":"şantiye"}"#.as_bytes(), &Mutex::new(()), |_| unreachable!(), |m| *g.borrow_mut() = m.into());
        assert_eq!((g.into_inner().as_str(), y.as_str()), ("şantiye", "{\"surum\":1}\n"));
    }
}
