//! Ölçüm: `cargo run --release --example olc -- <kök> [sorgu...]`
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::time::Instant;
use tara_cekirdek::indeks::Haric;
use tara_cekirdek::tarama::varsayilan_haric;
use tara_cekirdek::Sorgu;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let kok = std::path::PathBuf::from(&a[0]);
    let haric = Haric::yeni(&(if std::env::var("TARA_HARICSIZ").is_ok() { vec![] } else { varsayilan_haric() }), std::env::var("TARA_GIZLI").is_ok());
    let t0 = Instant::now();
    let hizli = std::env::var("TARA_MFT").is_ok();
    let mut ind = tara_cekirdek::tarama::tara_secenekli(&[kok], &haric, &AtomicU64::new(0), &AtomicBool::new(false), hizli);
    println!("tarama: {} öğe, {:.1} sn", ind.say(), t0.elapsed().as_secs_f64());
    println!("havuz: {:.1} MB ad + {:.1} MB katlı + {:.1} MB kayıt", ind.adlar.len() as f64 / 1e6, ind.katli.len() as f64 / 1e6, (ind.ents.len() * std::mem::size_of::<tara_cekirdek::indeks::Ent>()) as f64 / 1e6);
    let dosya = std::env::temp_dir().join("tara-olc.bin");
    let t1 = Instant::now();
    ind.kaydet(&dosya).unwrap();
    println!("kayıt: {:.2} sn, {:.1} MB", t1.elapsed().as_secs_f64(), std::fs::metadata(&dosya).unwrap().len() as f64 / 1e6);
    let t2 = Instant::now();
    ind = tara_cekirdek::Indeks::yukle(&dosya).unwrap();
    println!("yükleme: {:.2} sn", t2.elapsed().as_secs_f64());
    let _ = std::fs::remove_file(&dosya);
    for q in a.iter().skip(1) {
        let mut s = Sorgu { metin: q.clone(), sinir: 500, yolda: true, ..Default::default() };
        for tur in ["ad", "boyut"] {
            s.sirala = tur.into();
            let t = Instant::now();
            let c = ind.ara(&s).unwrap();
            println!("ara {q:?} sırala={tur}: {} sonuç, {:.1} ms", c.toplam, t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}
