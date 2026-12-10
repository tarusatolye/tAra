//! Bellek içi indeks: ad havuzları + sabit boyutlu kayıtlar; diske ikili olarak yazılır.
use crate::katla::{joker_eslesir, katla};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use walkdir::WalkDir;

pub const YOK: u32 = u32::MAX;
pub const KLASOR: u8 = 1;
pub const OLU: u8 = 4;
const SIHIR: &[u8; 6] = b"TARA01";

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub struct Ent {
    pub ad: u32,
    pub ad_u: u32,
    pub katli: u32,
    pub katli_u: u32,
    pub ata: u32,
    pub boyut: u64,
    pub tarih: u32,
    pub bayrak: u8,
}

impl Ent {
    pub fn klasor(&self) -> bool {
        self.bayrak & KLASOR != 0
    }
    pub fn olu(&self) -> bool {
        self.bayrak & OLU != 0
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Indeks {
    pub adlar: String,
    pub katli: String,
    pub ents: Vec<Ent>,
    #[serde(skip)]
    pub klasorler: HashMap<String, u32>,
    #[serde(skip)]
    pub olu: usize,
}

/// Hariç tutma kuralları: ad deseni (`node_modules`, `*.tmp`) ya da yol öneki (`C:\Windows\WinSxS`).
#[derive(Clone, Default)]
pub struct Haric {
    adlar: Vec<String>,
    yollar: Vec<String>,
    gizli_dahil: bool,
}

fn yol_normal(s: &str) -> String {
    let d: String = s.chars().map(|c| if c == '/' || c == '\\' { MAIN_SEPARATOR } else { c }).collect();
    let t = d.trim_end_matches(MAIN_SEPARATOR);
    t.to_lowercase()
}

impl Haric {
    pub fn yeni(liste: &[String], gizli_dahil: bool) -> Self {
        let mut h = Haric { gizli_dahil, ..Default::default() };
        for s in liste.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            if s.contains('/') || s.contains('\\') {
                h.yollar.push(yol_normal(s));
            } else {
                h.adlar.push(s.to_lowercase());
            }
        }
        h
    }

    pub fn disla(&self, yol: &Path, ad: &str, gizli: bool) -> bool {
        if gizli && !self.gizli_dahil {
            return true;
        }
        if !self.adlar.is_empty() {
            let a = ad.to_lowercase();
            if self.adlar.iter().any(|d| joker_eslesir(d, &a)) {
                return true;
            }
        }
        if !self.yollar.is_empty() {
            let y = yol_normal(&yol.to_string_lossy());
            let ayrac = MAIN_SEPARATOR.to_string();
            if self.yollar.iter().any(|p| y == *p || y.starts_with(&format!("{p}{ayrac}"))) {
                return true;
            }
        }
        false
    }
}

pub fn anahtar(p: &Path) -> String {
    let s = p.to_string_lossy().to_lowercase();
    s.trim_end_matches(|c| c == '\\' || c == '/').to_string()
}

#[cfg(windows)]
fn gizli_mi(m: &fs::Metadata, _ad: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x6 != 0
}
#[cfg(not(windows))]
fn gizli_mi(_m: &fs::Metadata, ad: &str) -> bool {
    ad.starts_with('.')
}

fn saniye(m: &fs::Metadata) -> u32 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs().min(u32::MAX as u64) as u32)
        .unwrap_or(0)
}

impl Indeks {
    pub fn say(&self) -> usize {
        self.ents.len() - self.olu
    }

    pub fn ad(&self, i: usize) -> &str {
        let e = &self.ents[i];
        &self.adlar[e.ad as usize..(e.ad + e.ad_u) as usize]
    }

    pub fn katli_ad(&self, i: usize) -> &str {
        let e = &self.ents[i];
        &self.katli[e.katli as usize..(e.katli + e.katli_u) as usize]
    }

    pub fn ekle(&mut self, ad: &str, ata: u32, boyut: u64, tarih: u32, klasor: bool) -> u32 {
        let k = katla(ad);
        let e = Ent {
            ad: self.adlar.len() as u32,
            ad_u: ad.len() as u32,
            katli: self.katli.len() as u32,
            katli_u: k.len() as u32,
            ata,
            boyut,
            tarih,
            bayrak: if klasor { KLASOR } else { 0 },
        };
        self.adlar.push_str(ad);
        self.katli.push_str(&k);
        self.ents.push(e);
        (self.ents.len() - 1) as u32
    }

    /// Kökün adı tam yoldur (`C:\`, `/`); alt öğeler göreli adla tutulur.
    pub fn yol(&self, i: usize) -> String {
        let mut parcalar: Vec<&str> = Vec::new();
        let mut k = i as u32;
        while k != YOK {
            parcalar.push(self.ad(k as usize));
            k = self.ents[k as usize].ata;
        }
        let mut s = String::new();
        for p in parcalar.iter().rev() {
            if !s.is_empty() && !s.ends_with(MAIN_SEPARATOR) {
                s.push(MAIN_SEPARATOR);
            }
            s.push_str(p);
        }
        s
    }

    pub fn kok_ekle(&mut self, yol: &Path) -> u32 {
        let i = self.ekle(&yol.to_string_lossy(), YOK, 0, 0, true);
        self.klasorler.insert(anahtar(yol), i);
        i
    }

    /// `klasor` altındaki her şeyi ekler (klasörün kendisi eklenmez).
    pub fn alt_agac_ekle(
        &mut self,
        klasor: &Path,
        ata: u32,
        haric: &Haric,
        sayac: Option<&AtomicU64>,
        iptal: Option<&AtomicBool>,
    ) {
        let mut yigin: Vec<u32> = vec![ata];
        let mut it = WalkDir::new(klasor).min_depth(1).follow_links(false).into_iter();
        while let Some(r) = it.next() {
            if iptal.map(|f| f.load(Ordering::Relaxed)).unwrap_or(false) {
                break;
            }
            let e = match r {
                Ok(e) => e,
                Err(_) => continue,
            };
            let ad = e.file_name().to_string_lossy().into_owned();
            let md = e.metadata().ok();
            let gizli = md.as_ref().map(|m| gizli_mi(m, &ad)).unwrap_or(false);
            let klasor_mi = e.file_type().is_dir();
            if haric.disla(e.path(), &ad, gizli) {
                if klasor_mi {
                    it.skip_current_dir();
                }
                continue;
            }
            let d = e.depth();
            yigin.truncate(d);
            let ebeveyn = yigin[d - 1];
            let (boyut, tarih) = match &md {
                Some(m) => (if klasor_mi { 0 } else { m.len() }, saniye(m)),
                None => (0, 0),
            };
            let k = self.ekle(&ad, ebeveyn, boyut, tarih, klasor_mi);
            if klasor_mi {
                yigin.push(k);
                self.klasorler.insert(anahtar(e.path()), k);
            }
            if let Some(s) = sayac {
                s.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Verilen klasörleri diskle karşılaştırıp indeksi günceller; değişen öğe sayısını döndürür.
    pub fn klasor_yenile(&mut self, yollar: &[PathBuf], haric: &Haric) -> usize {
        let mut hedef: HashMap<u32, PathBuf> = HashMap::new();
        for y in yollar {
            if let Some(&i) = self.klasorler.get(&anahtar(y)) {
                if !self.ents[i as usize].olu() {
                    hedef.insert(i, y.clone());
                }
            }
        }
        if hedef.is_empty() {
            return 0;
        }
        let mut cocuk: HashMap<u32, HashMap<String, u32>> = hedef.keys().map(|k| (*k, HashMap::new())).collect();
        for i in 0..self.ents.len() {
            let e = self.ents[i];
            if !e.olu() && e.ata != YOK {
                if let Some(m) = cocuk.get_mut(&e.ata) {
                    m.insert(self.ad(i).to_string(), i as u32);
                }
            }
        }
        let mut degisen = 0usize;
        for (idx, yol) in &hedef {
            if self.ents[*idx as usize].olu() {
                continue;
            }
            let okuma = match fs::read_dir(yol) {
                Ok(r) => r,
                Err(_) => {
                    self.ents[*idx as usize].bayrak |= OLU;
                    degisen += 1;
                    continue;
                }
            };
            let mut gorulen: HashSet<u32> = HashSet::new();
            let mevcut = &cocuk[idx];
            for r in okuma.flatten() {
                let ad = r.file_name().to_string_lossy().into_owned();
                let md = r.metadata().ok();
                let klasor = r.file_type().map(|t| t.is_dir()).unwrap_or(false);
                let gizli = md.as_ref().map(|m| gizli_mi(m, &ad)).unwrap_or(false);
                let tam = r.path();
                if haric.disla(&tam, &ad, gizli) {
                    continue;
                }
                let (boyut, tarih) = match &md {
                    Some(m) => (if klasor { 0 } else { m.len() }, saniye(m)),
                    None => (0, 0),
                };
                match mevcut.get(&ad) {
                    Some(&c) => {
                        gorulen.insert(c);
                        let e = &mut self.ents[c as usize];
                        if !klasor && (e.boyut != boyut || e.tarih != tarih) {
                            e.boyut = boyut;
                            e.tarih = tarih;
                            degisen += 1;
                        }
                    }
                    None => {
                        let k = self.ekle(&ad, *idx, boyut, tarih, klasor);
                        degisen += 1;
                        if klasor {
                            self.klasorler.insert(anahtar(&tam), k);
                            self.alt_agac_ekle(&tam, k, haric, None, None);
                        }
                    }
                }
            }
            for &c in mevcut.values() {
                if !gorulen.contains(&c) {
                    self.ents[c as usize].bayrak |= OLU;
                    degisen += 1;
                }
            }
        }
        // Ölü bir klasörün altındakiler de ölür (çocuk her zaman ebeveynden sonra gelir).
        for i in 0..self.ents.len() {
            let a = self.ents[i].ata;
            if a != YOK && self.ents[a as usize].olu() && !self.ents[i].olu() {
                self.ents[i].bayrak |= OLU;
            }
        }
        self.olu = self.ents.iter().filter(|e| e.olu()).count();
        let ents = &self.ents;
        self.klasorler.retain(|_, i| !ents[*i as usize].olu());
        degisen
    }

    pub fn harita_kur(&mut self) {
        self.klasorler.clear();
        let mut olu = 0;
        for i in 0..self.ents.len() {
            let e = self.ents[i];
            if e.olu() {
                olu += 1;
            } else if e.klasor() {
                let a = anahtar(Path::new(&self.yol(i)));
                self.klasorler.insert(a, i as u32);
            }
        }
        self.olu = olu;
    }

    /// Ölü kayıtlar fazlaysa havuzları yeniden kurar.
    pub fn gerekirse_sikistir(&mut self) {
        if self.olu * 5 > self.ents.len().max(1) {
            self.sikistir();
        }
    }

    pub fn sikistir(&mut self) {
        let mut yeni = Indeks::default();
        let mut esle = vec![YOK; self.ents.len()];
        for i in 0..self.ents.len() {
            let e = self.ents[i];
            if e.olu() {
                continue;
            }
            let ata = if e.ata == YOK { YOK } else { esle[e.ata as usize] };
            esle[i] = yeni.ekle(self.ad(i), ata, e.boyut, e.tarih, e.klasor());
        }
        yeni.harita_kur();
        *self = yeni;
    }

    pub fn kaydet(&self, yol: &Path) -> std::io::Result<()> {
        if let Some(d) = yol.parent() {
            fs::create_dir_all(d)?;
        }
        let gecici = yol.with_extension("tmp");
        {
            let mut w = BufWriter::with_capacity(1 << 20, fs::File::create(&gecici)?);
            w.write_all(SIHIR)?;
            bincode::serialize_into(&mut w, self).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            w.flush()?;
        }
        fs::rename(&gecici, yol)
    }

    pub fn yukle(yol: &Path) -> Option<Indeks> {
        let mut r = BufReader::with_capacity(1 << 20, fs::File::open(yol).ok()?);
        let mut m = [0u8; 6];
        r.read_exact(&mut m).ok()?;
        if &m != SIHIR {
            return None;
        }
        let mut i: Indeks = bincode::deserialize_from(r).ok()?;
        i.harita_kur();
        Some(i)
    }
}

/// Ağaç taramasını iş parçacıklarına bölen hızlı yol (ilk tarama için).
impl Indeks {
    /// `kopya`nın (0. kayıt yer tutucu) içeriğini `ata` altına ekler; çocuk her zaman ebeveynden sonra kalır.
    /// Ayrı taranmış bir kök alt ağacını verilen kök kaydının altına ekler.
    pub fn birlestir_kok(&mut self, kopya: Indeks, ata: u32) {
        self.birlestir(kopya, ata);
    }

    fn birlestir(&mut self, kopya: Indeks, ata: u32) {
        let (ad_oft, kat_oft) = (self.adlar.len() as u32, self.katli.len() as u32);
        let taban = self.ents.len() as u32;
        self.adlar.push_str(&kopya.adlar);
        self.katli.push_str(&kopya.katli);
        let esle = |i: u32| if i == 0 { ata } else { taban + i - 1 };
        for e in kopya.ents.iter().skip(1) {
            let mut y = *e;
            y.ad += ad_oft;
            y.katli += kat_oft;
            y.ata = esle(e.ata);
            self.ents.push(y);
        }
        for (k, v) in kopya.klasorler {
            if v != 0 {
                self.klasorler.insert(k, esle(v));
            }
        }
    }

    /// Açılışta hızlı güncelleme için: değişme zamanı kayıttakinden farklı olan klasörler (paralel `stat`).
    /// Dönen: (kayıt no, yol, diskteki değişme zamanı). Okuma kilidiyle çağrılabilir.
    pub fn degisen_klasorler(&self, kokler: &[PathBuf]) -> Vec<(u32, PathBuf, u32)> {
        use rayon::prelude::*;
        let canli_kok = |y: &str| kokler.iter().any(|k| y.to_lowercase().starts_with(&k.to_string_lossy().to_lowercase()) && k.exists());
        let adaylar: Vec<u32> = (0..self.ents.len() as u32)
            .filter(|&i| {
                let e = &self.ents[i as usize];
                e.klasor() && !e.olu() && e.ata != YOK
            })
            .collect();
        adaylar
            .par_iter()
            .filter_map(|&i| {
                let yol = self.yol(i as usize);
                let md = fs::metadata(&yol).ok()?;
                let s = saniye(&md);
                if s != self.ents[i as usize].tarih && canli_kok(&yol) {
                    Some((i, PathBuf::from(yol), s))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Değişen klasörleri yeniden okur ve kayıtlı değişme zamanlarını günceller; değişen öğe sayısını döndürür.
    pub fn degisenleri_uygula(&mut self, liste: &[(u32, PathBuf, u32)], haric: &Haric) -> usize {
        let yollar: Vec<PathBuf> = liste.iter().map(|(_, y, _)| y.clone()).collect();
        let n = self.klasor_yenile(&yollar, haric);
        for (i, _, s) in liste {
            if let Some(e) = self.ents.get_mut(*i as usize) {
                e.tarih = *s;
            }
        }
        n
    }

    pub fn alt_agac_paralel(&mut self, klasor: &Path, ata: u32, haric: &Haric, sayac: &AtomicU64, iptal: &AtomicBool) {
        use rayon::prelude::*;
        const DERINLIK: usize = 3;
        let mut sinir: Vec<(PathBuf, u32)> = vec![(klasor.to_path_buf(), ata)];
        let mut isler: Vec<(PathBuf, u32)> = Vec::new();
        for d in 0..DERINLIK {
            let mut sonraki = Vec::new();
            for (yol, idx) in sinir {
                let okuma = match fs::read_dir(&yol) {
                    Ok(r) => r,
                    Err(_) => continue,
                };
                for r in okuma.flatten() {
                    let ad = r.file_name().to_string_lossy().into_owned();
                    let md = r.metadata().ok();
                    let klasor_mi = r.file_type().map(|t| t.is_dir()).unwrap_or(false);
                    let gizli = md.as_ref().map(|m| gizli_mi(m, &ad)).unwrap_or(false);
                    let tam = r.path();
                    if haric.disla(&tam, &ad, gizli) {
                        continue;
                    }
                    let (boyut, tarih) = match &md {
                        Some(m) => (if klasor_mi { 0 } else { m.len() }, saniye(m)),
                        None => (0, 0),
                    };
                    let k = self.ekle(&ad, idx, boyut, tarih, klasor_mi);
                    sayac.fetch_add(1, Ordering::Relaxed);
                    if klasor_mi {
                        self.klasorler.insert(anahtar(&tam), k);
                        if d + 1 < DERINLIK {
                            sonraki.push((tam, k));
                        } else {
                            isler.push((tam, k));
                        }
                    }
                }
            }
            sinir = sonraki;
        }
        let parcalar: Vec<(u32, Indeks)> = isler
            .par_iter()
            .map(|(yol, k)| {
                let mut alt = Indeks::default();
                alt.ekle("", YOK, 0, 0, true);
                if !iptal.load(Ordering::Relaxed) {
                    alt.alt_agac_ekle(yol, 0, haric, Some(sayac), Some(iptal));
                }
                (*k, alt)
            })
            .collect();
        for (k, alt) in parcalar {
            self.birlestir(alt, k);
        }
    }
}
