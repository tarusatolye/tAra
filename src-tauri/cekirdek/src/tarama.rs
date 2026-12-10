//! Sürücü listesi ve tam tarama.
use crate::indeks::{Haric, Indeks};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};

#[derive(Clone, Serialize, Debug)]
pub struct Surucu {
    pub yol: String,
    pub ad: String,
    /// sabit | cikarilabilir | ag | diger
    pub tur: String,
    pub dosya_sistemi: String,
}

#[cfg(windows)]
pub fn suruculer() -> Vec<Surucu> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
    let mut v = Vec::new();
    let maske = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if maske & (1 << i) == 0 {
            continue;
        }
        let harf = (b'A' + i as u8) as char;
        let yol = format!("{harf}:\\");
        let w: Vec<u16> = yol.encode_utf16().chain(std::iter::once(0)).collect();
        let tur = match unsafe { GetDriveTypeW(PCWSTR(w.as_ptr())) } {
            3 => "sabit",
            2 => "cikarilabilir",
            4 => "ag",
            _ => "diger",
        };
        if tur == "diger" {
            continue;
        }
        let (mut ad, mut fs) = (String::new(), String::new());
        if tur != "ag" {
            let mut etiket = [0u16; 261];
            let mut sistem = [0u16; 261];
            let ok = unsafe {
                GetVolumeInformationW(PCWSTR(w.as_ptr()), Some(&mut etiket), None, None, None, Some(&mut sistem)).is_ok()
            };
            if ok {
                ad = String::from_utf16_lossy(&etiket).trim_end_matches('\0').to_string();
                fs = String::from_utf16_lossy(&sistem).trim_end_matches('\0').to_string();
            }
        }
        v.push(Surucu { yol, ad, tur: tur.into(), dosya_sistemi: fs });
    }
    v
}

#[cfg(not(windows))]
pub fn suruculer() -> Vec<Surucu> {
    let mut v = vec![Surucu { yol: "/".into(), ad: "Macintosh HD".into(), tur: "sabit".into(), dosya_sistemi: String::new() }];
    if let Ok(r) = std::fs::read_dir("/Volumes") {
        for e in r.flatten() {
            let p = e.path();
            if std::fs::symlink_metadata(&p).map(|m| m.file_type().is_symlink()).unwrap_or(true) {
                continue;
            }
            v.push(Surucu {
                yol: p.to_string_lossy().into_owned(),
                ad: e.file_name().to_string_lossy().into_owned(),
                tur: "cikarilabilir".into(),
                dosya_sistemi: String::new(),
            });
        }
    }
    v
}

/// Platformun kendiliğinden hariç tuttuğu yerler (kullanıcı listesine eklenir).
pub fn varsayilan_haric() -> Vec<String> {
    #[cfg(windows)]
    {
        Vec::new() // Everything gibi her şey indekslenir; kullanıcı Ayarlar'dan hariç tutabilir
    }
    #[cfg(not(windows))]
    {
        vec![
            "/System/Volumes".into(),
            "/Volumes".into(),
            "/dev".into(),
            "/private/var/vm".into(),
        ]
    }
}

/// Seçili köklerin hepsini tarayıp yeni bir indeks üretir.
pub fn tara(kokler: &[PathBuf], haric: &Haric, sayac: &AtomicU64, iptal: &AtomicBool) -> Indeks {
    // NTFS tablosunu doğrudan okuma (mft.rs) deneyseldir: bu makinede yürüyüşten yavaş ve eksik çıktı; varsayılan kapalı.
    tara_secenekli(kokler, haric, sayac, iptal, std::env::var("TARA_MFT").is_ok())
}

/// `hizli`: Windows'ta NTFS tablosunu doğrudan okumayı dener (yönetici yetkisi gerekir), olmazsa yürür.
pub fn tara_secenekli(kokler: &[PathBuf], haric: &Haric, sayac: &AtomicU64, iptal: &AtomicBool, hizli: bool) -> Indeks {
    let mut ind = Indeks::default();
    #[cfg(windows)]
    let mut kalan: Vec<&PathBuf> = Vec::new();
    #[cfg(not(windows))]
    let kalan: Vec<&PathBuf> = kokler.iter().collect();
    #[cfg(windows)]
    for k in kokler {
        if !Path::new(k).exists() {
            continue;
        }
        if hizli && k.to_string_lossy().trim_end_matches('\\').len() == 2 {
            match crate::mft::mft_ekle(&mut ind, k, haric, sayac, iptal) {
                Ok(()) => continue,
                Err(e) => {
                    if std::env::var("TARA_HATA").is_ok() {
                        eprintln!("hızlı tarama olmadı ({}): {e}", k.display());
                    }
                }
            }
        }
        kalan.push(k);
    }
    #[cfg(not(windows))]
    let _ = hizli;
    // Sürücüler aynı anda taranır: toplam süre en yavaş sürücüyle sınırlıdır (toplamı değil).
    use rayon::prelude::*;
    let parcalar: Vec<(&PathBuf, Indeks)> = kalan
        .par_iter()
        .filter(|k| Path::new(k).exists())
        .map(|k| {
            let mut alt = Indeks::default();
            alt.ekle("", crate::indeks::YOK, 0, 0, true);
            alt.alt_agac_paralel(k, 0, haric, sayac, iptal);
            (*k, alt)
        })
        .collect();
    for (k, alt) in parcalar {
        let i = ind.kok_ekle(k);
        ind.birlestir_kok(alt, i);
    }
    ind
}
