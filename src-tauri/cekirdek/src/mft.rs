//! Windows NTFS: ana dosya tablosunu ($MFT) doğrudan okuyarak çok hızlı indeks kurar.
//! Birim tutamacı için yönetici yetkisi gerekir; açılamazsa çağıran yürüyerek taramaya döner.
use crate::indeks::{anahtar, Haric, Indeks};
use rayon::prelude::*;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, MAIN_SEPARATOR};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const KOK_KAYDI: u64 = 5;
const SISTEM_KAYITLARI: u64 = 24;
const BLOK: usize = 8 << 20;

struct Kayit {
    no: u32,
    ata: u32,
    bayrak: u8, // 1 klasör, 2 gizli/sistem, 4 yeniden-ayrıştırma noktası
    boyut: u64,
    tarih: u32,
    ad_bas: u32,
    ad_u: u32,
}

fn u16_al(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_al(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64_al(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

/// Güncelleme dizisini (fixup) uygular; kayıt bozuksa false.
fn duzelt(kayit: &mut [u8]) -> bool {
    if kayit.len() < 48 || &kayit[0..4] != b"FILE" {
        return false;
    }
    let (usa, n) = (u16_al(kayit, 4) as usize, u16_al(kayit, 6) as usize);
    if n < 2 || usa + n * 2 > kayit.len() {
        return false;
    }
    let isaret = [kayit[usa], kayit[usa + 1]];
    for i in 1..n {
        let son = i * 512 - 2;
        if son + 2 > kayit.len() || kayit[son..son + 2] != isaret {
            return false;
        }
        kayit[son] = kayit[usa + i * 2];
        kayit[son + 1] = kayit[usa + i * 2 + 1];
    }
    true
}

fn dosya_zamani_saniye(t: u64) -> u32 {
    (t / 10_000_000).saturating_sub(11_644_473_600).min(u32::MAX as u64) as u32
}

/// Tek kaydı ayrıştırır. Ad UTF-16'dan çevrilip `arsiv`e eklenir.
fn ayristir(no: u32, k: &[u8], arsiv: &mut String, cikti: &mut Vec<Kayit>) {
    let bayrak = u16_al(k, 0x16);
    if bayrak & 1 == 0 {
        return; // kullanımda değil
    }
    let taban = u64_al(k, 0x20) & 0xFFFF_FFFF_FFFF;
    let ek = taban != 0; // uzantı kaydı: yalnız ek adlar (çok bağlantılı dosyalar) alınır
    let no = if ek { taban as u32 } else { no };
    let mut o = u16_al(k, 0x14) as usize;
    let mut baglanti = false;
    let mut adlar: Vec<(usize, usize, u32, u32)> = Vec::new(); // (bas, uzunluk, ata, dosya bayrağı)
    let (mut boyut, mut tarih) = (0u64, 0u32);
    while o + 8 <= k.len() {
        let tur = u32_al(k, o);
        if tur == 0xFFFF_FFFF {
            break;
        }
        let uzunluk = u32_al(k, o + 4) as usize;
        if uzunluk < 16 || o + uzunluk > k.len() {
            break;
        }
        let dis = k[o + 8] != 0;
        let ad_uzunlugu = k[o + 9];
        match tur {
            0x10 if !dis && !ek => {
                let c = o + u16_al(k, o + 0x14) as usize;
                if c + 16 <= k.len() {
                    tarih = dosya_zamani_saniye(u64_al(k, c + 8));
                }
            }
            0x30 if !dis => {
                let c = o + u16_al(k, o + 0x14) as usize;
                if c + 0x42 <= k.len() {
                    let alan = k[c + 0x41];
                    let uz = k[c + 0x40] as usize;
                    if alan != 2 && c + 0x42 + uz * 2 <= k.len() {
                        adlar.push((c + 0x42, uz, (u64_al(k, c) & 0xFFFF_FFFF_FFFF) as u32, u32_al(k, c + 0x38)));
                    }
                }
            }
            0xC0 if !dis => {
                let c = o + u16_al(k, o + 0x14) as usize;
                if c + 4 <= k.len() {
                    let etiket = u32_al(k, c);
                    baglanti = etiket == 0xA000_000C || etiket == 0xA000_0003;
                }
            }
            0x80 if ad_uzunlugu == 0 && !ek => {
                boyut = if dis { u64_al(k, o + 0x30) } else { u32_al(k, o + 0x10) as u64 };
            }
            _ => {}
        }
        o += uzunluk;
    }
    let klasor = bayrak & 2 != 0;
    for (bas, uz, ata, dosya_bayragi) in adlar {
        let utf16: Vec<u16> = (0..uz).map(|i| u16_al(k, bas + i * 2)).collect();
        let metin = String::from_utf16_lossy(&utf16);
        let ad_bas = arsiv.len() as u32;
        arsiv.push_str(&metin);
        let mut b = 0u8;
        if klasor {
            b |= 1;
        }
        if dosya_bayragi & 0x6 != 0 {
            b |= 2;
        }
        if baglanti {
            b |= 4;
        }
        if ek {
            b |= 8;
        }
        cikti.push(Kayit { no, ata, bayrak: b, boyut: if klasor { 0 } else { boyut }, tarih, ad_bas, ad_u: metin.len() as u32 });
    }
}

struct Aralik {
    sanal: u64,
    bayt_ofset: u64,
    uzunluk: u64,
}

fn arabelleksiz_ac(birim: &str) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).custom_flags(if std::env::var("TARA_ARABELLEKSIZ").is_ok() { 0x2000_0000 } else { 0 }).open(birim)
}

/// `uz` bayt okur; verinin başladığı (4096 hizalı) kaymayı döndürür.
fn aralik_oku(f: &mut File, aralik: &[Aralik], bas: u64, uz: usize, tampon: &mut Vec<u8>) -> std::io::Result<usize> {
    tampon.clear();
    tampon.resize(uz + 4096, 0);
    let kayma = (4096 - (tampon.as_ptr() as usize % 4096)) % 4096;
    let mut yazildi = 0usize;
    for a in aralik {
        if yazildi >= uz {
            break;
        }
        let konum = bas + yazildi as u64;
        if konum >= a.sanal + a.uzunluk || konum < a.sanal {
            continue;
        }
        let ic = konum - a.sanal;
        let n = ((a.uzunluk - ic) as usize).min(uz - yazildi);
        f.seek(SeekFrom::Start(a.bayt_ofset + ic))?;
        f.read_exact(&mut tampon[kayma + yazildi..kayma + yazildi + n])?;
        yazildi += n;
    }
    Ok(kayma)
}

/// Dışarı (non-resident) bir özniteliğin veri aralıklarını çözer.
fn kosular(k0: &[u8], o: usize, uz: usize, kume: u64) -> Vec<Aralik> {
    let mut v = Vec::new();
    let mut p = o + u16_al(k0, o + 0x20) as usize;
    let (mut lcn, mut sanal) = (0i64, 0u64);
    while p < o + uz && k0[p] != 0 {
        let (ln, on) = ((k0[p] & 0x0F) as usize, (k0[p] >> 4) as usize);
        p += 1;
        if ln == 0 || on == 0 || p + ln + on > o + uz {
            break;
        }
        let mut len = 0u64;
        for i in 0..ln {
            len |= (k0[p + i] as u64) << (8 * i);
        }
        p += ln;
        let mut d = 0i64;
        for i in 0..on {
            d |= (k0[p + i] as i64) << (8 * i);
        }
        if k0[p + on - 1] & 0x80 != 0 {
            d -= 1i64 << (8 * on);
        }
        p += on;
        lcn += d;
        v.push(Aralik { sanal, bayt_ofset: lcn as u64 * kume, uzunluk: len * kume });
        sanal += len * kume;
    }
    v
}

/// `kok` (ör. `C:\`) biriminin tablosunu okuyup `ind`e ekler. Başarısızsa `Err`; çağıran yürüyüşe döner.
pub fn mft_ekle(ind: &mut Indeks, kok: &Path, haric: &Haric, sayac: &AtomicU64, iptal: &AtomicBool) -> Result<(), String> {
    let t0 = std::time::Instant::now();
    let hata_ayikla = std::env::var("TARA_HATA").is_ok();
    let kok_s = kok.to_string_lossy().into_owned();
    let harf = kok_s.chars().next().filter(|c| c.is_ascii_alphabetic()).ok_or("harf yok")?;
    let mut f = File::open(format!("\\\\.\\{}:", harf.to_ascii_uppercase())).map_err(|e| format!("birim açılamadı: {e}"))?;
    let mut onyukleme = vec![0u8; 512];
    f.read_exact(&mut onyukleme).map_err(|e| e.to_string())?;
    if &onyukleme[3..7] != b"NTFS" {
        return Err("NTFS değil".into());
    }
    let sektor = u16_al(&onyukleme, 0x0B) as u64;
    let kume = sektor * onyukleme[0x0D] as u64;
    let mft_ofset = u64_al(&onyukleme, 0x30) * kume;
    let kb = onyukleme[0x40] as i8;
    let kayit_boyu = if kb > 0 { kb as u64 * kume } else { 1u64 << (-kb) } as usize;
    if kayit_boyu < 512 || kayit_boyu > 65536 || kume == 0 {
        return Err("geçersiz önyükleme".into());
    }

    // 0. kayıt ($MFT) kendi veri aralıklarını verir.
    let mut k0 = vec![0u8; (kayit_boyu + 511) / 512 * 512];
    f.seek(SeekFrom::Start(mft_ofset)).map_err(|e| e.to_string())?;
    f.read_exact(&mut k0).map_err(|e| e.to_string())?;
    k0.truncate(kayit_boyu);
    if !duzelt(&mut k0) {
        return Err("$MFT kaydı bozuk".into());
    }
    let mut aralik: Vec<Aralik> = Vec::new();
    let mut gercek_boy = 0u64;
    let mut bitmap: Option<Vec<u8>> = None;
    let mut bitmap_kosu: Option<(Vec<Aralik>, usize)> = None;
    let mut o = u16_al(&k0, 0x14) as usize;
    while o + 8 <= k0.len() {
        let tur = u32_al(&k0, o);
        if tur == 0xFFFF_FFFF {
            break;
        }
        let uz = u32_al(&k0, o + 4) as usize;
        if uz < 16 || o + uz > k0.len() {
            break;
        }
        if tur == 0x80 && k0[o + 8] != 0 && k0[o + 9] == 0 {
            gercek_boy = u64_al(&k0, o + 0x30);
            aralik = kosular(&k0, o, uz, kume);
        } else if tur == 0xB0 && k0[o + 9] == 0 {
            if k0[o + 8] == 0 {
                let c = o + u16_al(&k0, o + 0x14) as usize;
                let n = u32_al(&k0, o + 0x10) as usize;
                if c + n <= k0.len() {
                    bitmap = Some(k0[c..c + n].to_vec());
                }
            } else {
                bitmap_kosu = Some((kosular(&k0, o, uz, kume), u64_al(&k0, o + 0x30) as usize));
            }
        }
        o += uz;
    }
    if aralik.is_empty() || gercek_boy == 0 {
        return Err("$MFT aralıkları okunamadı".into());
    }
    let toplam_sanal: u64 = aralik.iter().map(|a| a.uzunluk).sum();
    if std::env::var("TARA_HATA").is_ok() {
        eprintln!("mft aralık sayısı: {}, boyut: {} MB", aralik.len(), toplam_sanal >> 20);
    }
    let kayit_sayisi = (gercek_boy.min(toplam_sanal) / kayit_boyu as u64) as usize;

    let birim = format!("\\\\.\\{}:", harf.to_ascii_uppercase());
    let bitmap: Option<Vec<u8>> = bitmap.or_else(|| {
        if bitmap_kosu.is_none() {
            eprintln!("bitmap özniteliği bulunamadı");
        }
        let (kosu, boy) = bitmap_kosu?;
        let toplam: u64 = kosu.iter().map(|a| a.uzunluk).sum();
        let uz = ((boy + 4095) / 4096 * 4096).min(toplam as usize);
        let mut g = File::open(&birim).ok()?;
        let mut ham = Vec::new();
        let k = match aralik_oku(&mut g, &kosu, 0, uz, &mut ham) {
            Ok(k) => k,
            Err(e) => {
                eprintln!("bitmap okunamadı: {e} (koşu {}, boyut {boy}, uz {uz})", kosu.len());
                return None;
            }
        };
        Some(ham[k..k + boy.min(uz)].to_vec())
    });
    if std::env::var("TARA_HATA").is_ok() {
        let dolu = bitmap.as_ref().map(|b| b.iter().map(|x| x.count_ones() as usize).sum::<usize>());
        eprintln!("bitmap: {:?} kullanımda kayıt / {}", dolu, kayit_sayisi);
    }
    // Tabloyu bloklara bölüp her blok için ayrı tutamaçla (arabelleksiz, hizalı) paralel oku ve ayrıştır.
    let blok_kayit = (BLOK / kayit_boyu / 256).max(1) * 256;
    let blok_sayisi = (kayit_sayisi + blok_kayit - 1) / blok_kayit;
    let birim = format!("\\\\.\\{}:", harf.to_ascii_uppercase());
    let sonuclar: Vec<Result<(Vec<Kayit>, String), String>> = (0..blok_sayisi)
        .into_par_iter()
        .map(|bi| -> Result<(Vec<Kayit>, String), String> {
            if iptal.load(Ordering::Relaxed) {
                return Err("iptal".into());
            }
            let ilk = bi * blok_kayit;
            let n = blok_kayit.min(kayit_sayisi - ilk);
            let mut f = arabelleksiz_ac(&birim).map_err(|e| e.to_string())?;
            let mut ham: Vec<u8> = Vec::new();
            let (mut v, mut a) = (Vec::new(), String::new());
            // 256 kayıtlık alt bloklardan kullanımda olanları (bitmap) bitişik gruplar halinde oku.
            let alt_sayi = (n + 255) / 256;
            let kullanimda = |s: usize| -> bool {
                match &bitmap {
                    None => true,
                    Some(bm) => {
                        let (x, y) = ((ilk + s * 256) / 8, ((ilk + s * 256 + 256) / 8).min(bm.len()));
                        x >= bm.len() || bm[x..y].iter().any(|&b| b != 0)
                    }
                }
            };
            let mut s0 = 0;
            while s0 < alt_sayi {
                if !kullanimda(s0) {
                    s0 += 1;
                    continue;
                }
                let mut s1 = s0 + 1;
                while s1 < alt_sayi && kullanimda(s1) {
                    s1 += 1;
                }
                let grup_ilk = ilk + s0 * 256;
                let grup_n = ((s1 - s0) * 256).min(kayit_sayisi - grup_ilk);
                let bayt = grup_n * kayit_boyu;
                let okunacak = ((bayt + 4095) / 4096 * 4096).min((toplam_sanal - (grup_ilk * kayit_boyu) as u64) as usize);
                let kayma = aralik_oku(&mut f, &aralik, (grup_ilk * kayit_boyu) as u64, okunacak, &mut ham).map_err(|e| e.to_string())?;
                for (ki, k) in ham[kayma..kayma + bayt].chunks_mut(kayit_boyu).enumerate() {
                    if k.len() < kayit_boyu {
                        break;
                    }
                    let no = (grup_ilk + ki) as u64;
                    if (no >= SISTEM_KAYITLARI || no == KOK_KAYDI) && duzelt(k) {
                        ayristir(no as u32, k, &mut a, &mut v);
                    }
                }
                s0 = s1;
            }
            sayac.fetch_add(n as u64 / 2, Ordering::Relaxed);
            Ok((v, a))
        })
        .collect();
    let mut kayitlar: Vec<Kayit> = Vec::with_capacity(kayit_sayisi / 2);
    let mut arsiv = String::new();
    let (okuma_sure, ayristirma_sure) = (0f64, 0f64);
    for r in sonuclar {
        let (mut v, a) = r?;
        let oft = arsiv.len() as u32;
        for k in v.iter_mut() {
            k.ad_bas += oft;
        }
        arsiv.push_str(&a);
        kayitlar.append(&mut v);
    }
    if hata_ayikla {
        eprintln!("mft: {} kayıt adı, toplam {:.1} sn (disk okuma {:.1} sn, ayrıştırma {:.1} sn)", kayitlar.len(), t0.elapsed().as_secs_f64(), okuma_sure, ayristirma_sure);
    }
    // Uzantı kayıtlarındaki adlara taban kaydın boyut/tarih/tür bilgisini ver.
    {
        let mut ilk_konum = vec![u32::MAX; kayit_sayisi + 1];
        for (p, r) in kayitlar.iter().enumerate() {
            if r.bayrak & 8 == 0 && (r.no as usize) <= kayit_sayisi && ilk_konum[r.no as usize] == u32::MAX {
                ilk_konum[r.no as usize] = p as u32;
            }
        }
        for p in 0..kayitlar.len() {
            if kayitlar[p].bayrak & 8 != 0 {
                let no = kayitlar[p].no as usize;
                let t = if no <= kayit_sayisi { ilk_konum[no] } else { u32::MAX };
                if t == u32::MAX {
                    kayitlar[p].ata = u32::MAX;
                } else {
                    let (tb, tt, tbayrak) = { let b = &kayitlar[t as usize]; (b.boyut, b.tarih, b.bayrak) };
                    let r = &mut kayitlar[p];
                    r.boyut = tb;
                    r.tarih = tt;
                    r.bayrak = (tbayrak & 5) | (r.bayrak & 2);
                }
            }
        }
    }
    // Ebeveyn → çocuklar (sayma sıralaması), sonra kökten genişlik öncelikli gezip ebeveyn-önce sırayla ekle.
    let n_no = kayit_sayisi + 1;
    let mut bas = vec![0u32; n_no + 1];
    for r in &kayitlar {
        if (r.ata as usize) < n_no && r.no as u64 != KOK_KAYDI {
            bas[r.ata as usize + 1] += 1;
        }
    }
    for i in 0..n_no {
        bas[i + 1] += bas[i];
    }
    let mut doldur = bas.clone();
    let mut liste = vec![0u32; bas[n_no] as usize];
    for (p, r) in kayitlar.iter().enumerate() {
        if (r.ata as usize) < n_no && r.no as u64 != KOK_KAYDI && (r.no as u64) >= SISTEM_KAYITLARI {
            liste[doldur[r.ata as usize] as usize] = p as u32;
            doldur[r.ata as usize] += 1;
        }
    }
    let kok_idx = ind.kok_ekle(kok);
    let ayrac = MAIN_SEPARATOR;
    let mut kuyruk: VecDeque<(u32, u32, String)> = VecDeque::new();
    kuyruk.push_back((KOK_KAYDI as u32, kok_idx, kok_s.trim_end_matches(ayrac).to_string()));
    while let Some((no, idx, yol)) = kuyruk.pop_front() {
        let (a, b) = (bas[no as usize] as usize, bas[no as usize + 1] as usize);
        for &p in &liste[a..b] {
            let r = &kayitlar[p as usize];
            if r.no == no {
                continue;
            }
            let ad = &arsiv[r.ad_bas as usize..(r.ad_bas + r.ad_u) as usize];
            let tam = format!("{yol}{ayrac}{ad}");
            if haric.disla(Path::new(&tam), ad, r.bayrak & 2 != 0) {
                continue;
            }
            let k = ind.ekle(ad, idx, r.boyut, r.tarih, r.bayrak & 1 != 0);
            if r.bayrak & 1 != 0 {
                ind.klasorler.insert(anahtar(Path::new(&tam)), k);
                if r.bayrak & 4 == 0 {
                    kuyruk.push_back((r.no, k, tam));
                }
            }
        }
    }
    if hata_ayikla {
        eprintln!("ağaç kuruldu: {:.1} sn", t0.elapsed().as_secs_f64());
    }
    Ok(())
}
