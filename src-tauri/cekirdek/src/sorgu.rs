//! Arama: alt dize, joker, düzenli ifade; tür/boyut/tarih/sürücü süzgeçleri; sıralama.
use crate::indeks::{Indeks, YOK};
use crate::katla::katla;
use rayon::prelude::*;
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Sorgu {
    pub metin: String,
    pub buyuk_kucuk: bool,
    pub tam_sozcuk: bool,
    pub duzenli: bool,
    pub yolda: bool,
    /// hepsi | klasor | belge | resim | ses | video | arsiv | kod
    pub tur: String,
    pub en_az: Option<u64>,
    pub en_cok: Option<u64>,
    pub tarih_bas: Option<u32>,
    pub tarih_bit: Option<u32>,
    /// Yalnız bu kökün (sürücünün) altında ara.
    pub kok: Option<String>,
    /// ad | yol | boyut | tarih
    pub sirala: String,
    pub azalan: bool,
    pub atla: usize,
    pub sinir: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Sonuc {
    pub ad: String,
    pub yol: String,
    pub klasor_yolu: String,
    pub boyut: u64,
    pub tarih: u32,
    pub klasor: bool,
}

#[derive(Serialize, Debug)]
pub struct SorguCevabi {
    pub toplam: usize,
    pub sonuclar: Vec<Sonuc>,
}

enum Esle {
    Alt(String),
    Dizi(Regex),
    Uzanti(Vec<String>),
    Son(String),
    Basla(String),
}

struct Terim {
    esle: Esle,
    /// Büyük/küçük harf duyarlıysa özgün ad, değilse katlanmış ad üzerinde eşlenir.
    ozgun: bool,
    /// Terim yol ayracı içeriyorsa tam yola karşı eşlenir.
    tam_yol: bool,
    tam_sozcuk: bool,
}

pub(crate) fn parcala(metin: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut s = String::new();
    let mut tirnak = false;
    for c in metin.chars() {
        match c {
            '"' => tirnak = !tirnak,
            c if c.is_whitespace() && !tirnak => {
                if !s.is_empty() {
                    v.push(std::mem::take(&mut s));
                }
            }
            c => s.push(c),
        }
    }
    if !s.is_empty() {
        v.push(s);
    }
    v
}

fn joker_regex(desen: &str) -> String {
    let mut r = String::from("^");
    for c in desen.chars() {
        match c {
            '*' => r.push_str(".*"),
            '?' => r.push('.'),
            c => r.push_str(&regex::escape(&c.to_string())),
        }
    }
    r.push('$');
    r
}

fn terim_yap(t: &str, s: &Sorgu) -> Result<Terim, String> {
    let ozgun = s.buyuk_kucuk;
    let tam_yol = !s.duzenli && (t.contains('\\') || t.contains('/'));
    if let Some(u) = t.strip_prefix("ext:").or_else(|| t.strip_prefix("uzanti:")) {
        let l = u.split(|c| c == ';' || c == ',').map(|x| x.trim_start_matches('.').to_lowercase()).filter(|x| !x.is_empty()).collect();
        return Ok(Terim { esle: Esle::Uzanti(l), ozgun: false, tam_yol: false, tam_sozcuk: false });
    }
    if s.duzenli {
        let desen = if ozgun { t.to_string() } else { format!("(?i){t}") };
        let r = Regex::new(&desen).map_err(|e| format!("Düzenli ifade geçersiz: {e}"))?;
        return Ok(Terim { esle: Esle::Dizi(r), ozgun: true, tam_yol, tam_sozcuk: false });
    }
    if t.contains('*') || t.contains('?') {
        let d = if ozgun { t.to_string() } else { katla(t) };
        let sade = |x: &str| !x.is_empty() && !x.contains('*') && !x.contains('?');
        if let Some(l) = d.strip_prefix('*').filter(|l| sade(l)) {
            return Ok(Terim { esle: Esle::Son(l.to_string()), ozgun, tam_yol, tam_sozcuk: false });
        }
        if let Some(l) = d.strip_suffix('*').filter(|l| sade(l)) {
            return Ok(Terim { esle: Esle::Basla(l.to_string()), ozgun, tam_yol, tam_sozcuk: false });
        }
        let r = Regex::new(&joker_regex(&d)).map_err(|e| e.to_string())?;
        return Ok(Terim { esle: Esle::Dizi(r), ozgun, tam_yol, tam_sozcuk: false });
    }
    let d = if ozgun { t.to_string() } else { katla(t) };
    Ok(Terim { esle: Esle::Alt(d), ozgun, tam_yol, tam_sozcuk: s.tam_sozcuk })
}

fn sozcuk_sinirinda(h: &str, t: &str) -> bool {
    let mut bas = 0;
    while let Some(p) = h[bas..].find(t) {
        let a = bas + p;
        let b = a + t.len();
        let once = h[..a].chars().next_back().map(|c| !c.is_alphanumeric()).unwrap_or(true);
        let sonra = h[b..].chars().next().map(|c| !c.is_alphanumeric()).unwrap_or(true);
        if once && sonra {
            return true;
        }
        bas = a + h[a..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    false
}

fn uzanti(ad: &str) -> &str {
    match ad.rfind('.') {
        Some(p) if p > 0 => &ad[p + 1..],
        _ => "",
    }
}

fn eslesir(t: &Terim, h: &str) -> bool {
    match &t.esle {
        Esle::Alt(d) => {
            if t.tam_sozcuk {
                sozcuk_sinirinda(h, d)
            } else {
                h.contains(d.as_str())
            }
        }
        Esle::Dizi(r) => r.is_match(h),
        Esle::Son(d) => h.ends_with(d.as_str()),
        Esle::Basla(d) => h.starts_with(d.as_str()),
        Esle::Uzanti(l) => {
            let u = uzanti(h).to_lowercase();
            l.iter().any(|x| *x == u)
        }
    }
}

fn tur_uzantilari(tur: &str) -> Option<&'static [&'static str]> {
    Some(match tur {
        "belge" => &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "rtf", "odt", "ods", "odp", "md", "csv", "epub"],
        "resim" => &["png", "jpg", "jpeg", "gif", "bmp", "webp", "svg", "tif", "tiff", "heic", "ico", "raw"],
        "ses" => &["mp3", "wav", "flac", "aac", "ogg", "m4a", "wma", "opus"],
        "video" => &["mp4", "mkv", "avi", "mov", "wmv", "webm", "m4v", "flv"],
        "arsiv" => &["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "tgz", "iso", "dmg"],
        "kod" => &[
            "rs", "ts", "tsx", "js", "jsx", "py", "c", "cpp", "h", "hpp", "cs", "java", "go", "json", "toml", "yaml", "yml", "html",
            "css", "sh", "ps1", "sql", "kt", "swift", "php", "rb", "lua", "vue",
        ],
        _ => return None,
    })
}

impl Indeks {
    pub fn ara(&self, s: &Sorgu) -> Result<SorguCevabi, String> {
        let n = self.ents.len();
        let terimler: Vec<Terim> = parcala(&s.metin).iter().map(|t| terim_yap(t, s)).collect::<Result<_, _>>()?;

        let mut ok: Vec<bool> = self.ents.par_iter().map(|e| !e.olu() && e.ata != YOK).collect();

        for t in &terimler {
            let mut m: Vec<bool> = (0..n)
                .into_par_iter()
                .map(|i| {
                    if !ok[i] {
                        return false;
                    }
                    if t.tam_yol {
                        let y = self.yol(i);
                        let h = if t.ozgun { y } else { katla(&y) };
                        eslesir(t, &h)
                    } else if t.ozgun {
                        eslesir(t, self.ad(i))
                    } else {
                        eslesir(t, self.katli_ad(i))
                    }
                })
                .collect();
            if s.yolda && !t.tam_yol && !matches!(t.esle, Esle::Uzanti(_)) {
                // Üst klasörlerinden biri eşleşen öğe de eşleşir.
                for i in 0..n {
                    let a = self.ents[i].ata;
                    if !m[i] && a != YOK && m[a as usize] && ok[i] {
                        m[i] = true;
                    }
                }
            }
            ok.par_iter_mut().zip(m.par_iter()).for_each(|(o, m)| *o = *o && *m);
        }

        let kok_idx: Option<Vec<u32>> = s.kok.as_ref().map(|_| {
            let mut v = vec![YOK; n];
            for i in 0..n {
                v[i] = if self.ents[i].ata == YOK { i as u32 } else { v[self.ents[i].ata as usize] };
            }
            v
        });
        let kok_hedef: Option<u32> = s.kok.as_ref().and_then(|k| {
            self.ents.iter().enumerate().find(|(i, e)| e.ata == YOK && !e.olu() && self.ad(*i).eq_ignore_ascii_case(k)).map(|(i, _)| i as u32)
        });
        if s.kok.is_some() && kok_hedef.is_none() {
            return Ok(SorguCevabi { toplam: 0, sonuclar: vec![] });
        }

        let uzantilar = tur_uzantilari(&s.tur);
        let boyut_suzgeci = s.en_az.is_some() || s.en_cok.is_some();
        let mut idx: Vec<u32> = (0..n as u32)
            .into_par_iter()
            .filter(|&i| {
                let i = i as usize;
                if !ok[i] {
                    return false;
                }
                let e = &self.ents[i];
                if s.tur == "klasor" && !e.klasor() {
                    return false;
                }
                if let Some(u) = uzantilar {
                    if e.klasor() {
                        return false;
                    }
                    let x = uzanti(self.ad(i)).to_ascii_lowercase();
                    if !u.contains(&x.as_str()) {
                        return false;
                    }
                }
                if boyut_suzgeci {
                    if e.klasor() {
                        return false;
                    }
                    if s.en_az.map(|a| e.boyut < a).unwrap_or(false) || s.en_cok.map(|a| e.boyut > a).unwrap_or(false) {
                        return false;
                    }
                }
                if s.tarih_bas.map(|a| e.tarih < a).unwrap_or(false) || s.tarih_bit.map(|a| e.tarih > a).unwrap_or(false) {
                    return false;
                }
                if let (Some(v), Some(h)) = (&kok_idx, kok_hedef) {
                    if v[i] != h {
                        return false;
                    }
                }
                true
            })
            .collect();

        let toplam = idx.len();
        let sinir = if s.sinir == 0 { 500 } else { s.sinir };
        let ilk = s.atla.min(toplam);
        let son = (ilk + sinir).min(toplam);
        let azalan = s.azalan;
        let kars = |a: &u32, b: &u32| {
            let (a, b) = (*a as usize, *b as usize);
            let o = match s.sirala.as_str() {
                "boyut" => self.ents[a].boyut.cmp(&self.ents[b].boyut),
                "tarih" => self.ents[a].tarih.cmp(&self.ents[b].tarih),
                "yol" => self.yol(a).to_lowercase().cmp(&self.yol(b).to_lowercase()),
                _ => self.katli_ad(a).cmp(self.katli_ad(b)),
            };
            let o = o.then(a.cmp(&b));
            if azalan {
                o.reverse()
            } else {
                o
            }
        };
        if son > 0 {
            if toplam > son * 2 && toplam > 2000 {
                idx.select_nth_unstable_by(son - 1, |a, b| kars(a, b));
                idx.truncate(son);
            }
            idx.par_sort_unstable_by(|a, b| kars(a, b));
        }
        let sonuclar = idx[ilk.min(idx.len())..son.min(idx.len())]
            .iter()
            .map(|&i| {
                let i = i as usize;
                let e = &self.ents[i];
                let yol = self.yol(i);
                let klasor_yolu = e.ata.checked_sub(0).filter(|a| *a != YOK).map(|a| self.yol(a as usize)).unwrap_or_default();
                Sonuc { ad: self.ad(i).to_string(), yol, klasor_yolu, boyut: e.boyut, tarih: e.tarih, klasor: e.klasor() }
            })
            .collect();
        Ok(SorguCevabi { toplam, sonuclar })
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::indeks::Haric;
    use std::fs;
    use std::sync::atomic::{AtomicBool, AtomicU64};

    fn ornek(ad: &str) -> (std::path::PathBuf, Indeks) {
        let kok = std::env::temp_dir().join(format!("tara-test-{}-{ad}", std::process::id()));
        let _ = fs::remove_dir_all(&kok);
        fs::create_dir_all(kok.join("Projeler/Kadıköy")).unwrap();
        fs::create_dir_all(kok.join("node_modules/x")).unwrap();
        fs::write(kok.join("Projeler/Kadıköy/Rapor-Kasım.pdf"), vec![0u8; 2048]).unwrap();
        fs::write(kok.join("Projeler/Kadıköy/plan.dwg"), vec![0u8; 10]).unwrap();
        fs::write(kok.join("Projeler/not.txt"), b"abc").unwrap();
        fs::create_dir_all(kok.join("d1/d2/d3/d4/d5")).unwrap();
        fs::write(kok.join("d1/d2/d3/d4/d5/derinlik.log"), b"x").unwrap();
        fs::write(kok.join("node_modules/x/gizli.js"), b"x").unwrap();
        let h = Haric::yeni(&["node_modules".to_string()], false);
        let ind = crate::tarama::tara(&[kok.clone()], &h, &AtomicU64::new(0), &AtomicBool::new(false));
        (kok, ind)
    }

    fn adlar(c: &SorguCevabi) -> Vec<String> {
        c.sonuclar.iter().map(|s| s.ad.clone()).collect()
    }

    #[test]
    fn arama_turleri() {
        let (kok, ind) = ornek("a");
        let q = |m: &str| Sorgu { metin: m.into(), ..Default::default() };
        assert_eq!(adlar(&ind.ara(&q("rapor kasim")).unwrap()), vec!["Rapor-Kasım.pdf"]);
        assert_eq!(adlar(&ind.ara(&q("*.dwg")).unwrap()), vec!["plan.dwg"]);
        assert_eq!(adlar(&ind.ara(&q("ext:txt")).unwrap()), vec!["not.txt"]);
        assert_eq!(adlar(&ind.ara(&q("KADIKOY")).unwrap()), vec!["Kadıköy"]);
        let d = ind.ara(&q("derinlik")).unwrap();
        assert_eq!(d.toplam, 1);
        assert_eq!(std::path::PathBuf::from(&d.sonuclar[0].yol), kok.join("d1").join("d2").join("d3").join("d4").join("d5").join("derinlik.log"));
        assert_eq!(ind.ara(&q("d4")).unwrap().toplam, 1);
        assert!(ind.ara(&q("gizli")).unwrap().toplam == 0, "hariç tutulan indekse girmemeli");
        let mut s = q("kadikoy");
        s.yolda = true;
        assert_eq!(ind.ara(&s).unwrap().toplam, 3, "klasör + içindeki iki dosya");
        let mut s = q(r"^plan\.(dwg|dxf)$");
        s.duzenli = true;
        assert_eq!(ind.ara(&s).unwrap().toplam, 1);
        let mut s = q("");
        s.tur = "belge".into();
        assert_eq!(adlar(&ind.ara(&s).unwrap()), vec!["not.txt", "Rapor-Kasım.pdf"]);
        let mut s = q("");
        s.en_az = Some(1000);
        assert_eq!(adlar(&ind.ara(&s).unwrap()), vec!["Rapor-Kasım.pdf"]);
        let _ = fs::remove_dir_all(kok);
    }

    #[test]
    fn degisiklik_izleme_ve_kayit() {
        let (kok, mut ind) = ornek("b");
        let h = Haric::yeni(&["node_modules".to_string()], false);
        fs::write(kok.join("Projeler/yeni.txt"), b"1").unwrap();
        fs::remove_file(kok.join("Projeler/not.txt")).unwrap();
        fs::create_dir_all(kok.join("Projeler/Yeni Klasör/ic")).unwrap();
        fs::write(kok.join("Projeler/Yeni Klasör/ic/derin.md"), b"d").unwrap();
        let n = ind.klasor_yenile(&[kok.join("Projeler")], &h);
        assert!(n >= 3);
        let q = |m: &str| Sorgu { metin: m.into(), ..Default::default() };
        assert_eq!(ind.ara(&q("yeni.txt")).unwrap().toplam, 1);
        assert_eq!(ind.ara(&q("not.txt")).unwrap().toplam, 0);
        assert_eq!(ind.ara(&q("derin.md")).unwrap().toplam, 1);
        // Silinen klasör ve altı ölür.
        fs::remove_dir_all(kok.join("Projeler/Kadıköy")).unwrap();
        ind.klasor_yenile(&[kok.join("Projeler")], &h);
        assert_eq!(ind.ara(&q("rapor")).unwrap().toplam, 0);
        // Kayıt ve yükleme.
        ind.sikistir();
        let dosya = kok.join("indeks.bin");
        ind.kaydet(&dosya).unwrap();
        let y = Indeks::yukle(&dosya).unwrap();
        let bulunan = y.ara(&q("derin.md")).unwrap().sonuclar[0].yol.clone();
        assert_eq!(std::path::PathBuf::from(bulunan), kok.join("Projeler").join("Yeni Klasör").join("ic").join("derin.md"));
        let _ = fs::remove_dir_all(kok);
    }
}
