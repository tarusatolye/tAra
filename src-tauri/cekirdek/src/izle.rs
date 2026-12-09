//! Dosya sistemi değişikliklerini izler (Windows: ReadDirectoryChangesW, macOS: FSEvents) ve indeksi günceller.
use crate::indeks::{Haric, Indeks};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, RwLock};
use std::time::Duration;

pub struct Izleyici {
    _w: RecommendedWatcher,
    durdur: Arc<AtomicBool>,
}

impl Drop for Izleyici {
    fn drop(&mut self) {
        self.durdur.store(true, Ordering::Relaxed);
    }
}

/// `degisim` her güncellemede değişen öğe sayısı kadar artar (arayüz sayacı için).
pub fn izle(
    indeks: Arc<RwLock<Indeks>>,
    kokler: Vec<PathBuf>,
    haric: Haric,
    degisim: Arc<AtomicU64>,
) -> Result<Izleyici, String> {
    let (tx, rx) = channel::<PathBuf>();
    let mut w = notify::recommended_watcher(move |r: notify::Result<Event>| {
        if let Ok(e) = r {
            for p in e.paths {
                let _ = tx.send(p);
            }
        }
    })
    .map_err(|e| e.to_string())?;
    for k in &kokler {
        let _ = w.watch(k, RecursiveMode::Recursive);
    }
    let durdur = Arc::new(AtomicBool::new(false));
    let d2 = durdur.clone();
    std::thread::spawn(move || {
        let mut kirli: HashSet<PathBuf> = HashSet::new();
        loop {
            if d2.load(Ordering::Relaxed) {
                return;
            }
            match rx.recv_timeout(Duration::from_millis(600)) {
                Ok(p) => {
                    if let Some(ust) = p.parent() {
                        kirli.insert(ust.to_path_buf());
                    }
                    if p.is_dir() {
                        kirli.insert(p);
                    }
                    if kirli.len() < 5000 {
                        continue;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if kirli.is_empty() {
                continue;
            }
            let liste: Vec<PathBuf> = kirli.drain().collect();
            if let Ok(mut i) = indeks.write() {
                let n = i.klasor_yenile(&liste, &haric);
                i.gerekirse_sikistir();
                degisim.fetch_add(n as u64, Ordering::Relaxed);
            }
        }
    });
    Ok(Izleyici { _w: w, durdur })
}
