//! tAra: Tauri kabuğu. İndeks/arama mantığı `tara-cekirdek` kutusundadır.
#[cfg(windows)]
mod boru;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tara_cekirdek::indeks::{Haric, Indeks};
use tara_cekirdek::izle::{izle, Izleyici};
use tara_cekirdek::tarama::{suruculer, tara, varsayilan_haric, Surucu};
use tara_cekirdek::{Sorgu, SorguCevabi};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct KokAyar {
    yol: String,
    acik: bool,
}

fn yanlis() -> bool {
    false
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct Ayar {
    language: String,
    theme: String,
    start_at_login: bool,
    /// Girişte başlat varsayılanı bir kez açıldı mı (sonra kullanıcının seçimine saygı gösterilir).
    #[serde(default = "yanlis")]
    giris_ilk: bool,
    kapatinca_tepsi: bool,
    kisayol: String,
    /// Kullanıcı sürücü seçimine dokunmadıysa tüm sabit sürücüler indekslenir.
    kokler_ayarli: bool,
    kokler: Vec<KokAyar>,
    haric: Vec<String>,
    gizli_dahil: bool,
    buyuk_kucuk_varsayilan: bool,
    yolda_varsayilan: bool,
    /// Sütun genişlikleri ve görünürlük (arayüz yazar/okur; boşsa varsayılan).
    sutunlar: serde_json::Value,
    /// Son aramalar (en yeni başta).
    gecmis: Vec<String>,
    /// Kayıtlı aramalar: arayüzün tanımladığı nesneler.
    kayitli: Vec<serde_json::Value>,
}

impl Default for Ayar {
    fn default() -> Self {
        Ayar {
            language: "tr".into(),
            theme: "system".into(),
            start_at_login: true,
            giris_ilk: true,
            kapatinca_tepsi: true,
            kisayol: "Shift+F".into(),
            kokler_ayarli: false,
            kokler: vec![],
            haric: varsayilan_haric(),
            gizli_dahil: true,
            buyuk_kucuk_varsayilan: false,
            yolda_varsayilan: true,
            sutunlar: serde_json::Value::Null,
            gecmis: vec![],
            kayitli: vec![],
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SurucuAyar {
    #[serde(flatten)]
    s: Surucu,
    acik: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct DurumCevap {
    taraniyor: bool,
    sayi: u64,
    toplam: usize,
}

struct Durum {
    taraniyor: AtomicBool,
    tekrar: AtomicBool,
    sayac: AtomicU64,
    iptal: AtomicBool,
    degisim: AtomicU64,
}

struct Uyg {
    indeks: Arc<RwLock<Indeks>>,
    ayar: Mutex<Ayar>,
    durum: Arc<Durum>,
    izleyici: Mutex<Option<Izleyici>>,
    dizin: PathBuf,
    /// Genel kısayol kaydedilemediyse nedeni (başka bir program tutuyor olabilir).
    kisayol_hata: Mutex<String>,
}

impl Uyg {
    fn ayar_yolu(&self) -> PathBuf {
        self.dizin.join("ayarlar.json")
    }
    fn indeks_yolu(&self) -> PathBuf {
        self.dizin.join("indeks.bin")
    }
    fn ayar_kaydet(&self, a: &Ayar) {
        let _ = std::fs::create_dir_all(&self.dizin);
        if let Ok(s) = serde_json::to_string_pretty(a) {
            let _ = std::fs::write(self.ayar_yolu(), s);
        }
    }
}

fn etkin_kokler(a: &Ayar) -> Vec<PathBuf> {
    let list = suruculer();
    list.into_iter()
        .filter(|s| {
            if !a.kokler_ayarli {
                return s.tur == "sabit";
            }
            a.kokler.iter().any(|k| k.acik && k.yol.eq_ignore_ascii_case(&s.yol))
        })
        .map(|s| PathBuf::from(s.yol))
        .chain(a.kokler.iter().filter(|k| k.acik && !suruculer_icinde(&k.yol)).map(|k| PathBuf::from(&k.yol)))
        .collect()
}

/// Sürücü listesinde olmayan (ek klasör) kök mü?
fn suruculer_icinde(yol: &str) -> bool {
    suruculer().iter().any(|s| s.yol.eq_ignore_ascii_case(yol))
}

fn durum_gonder(app: &AppHandle) {
    let u = app.state::<Uyg>();
    let toplam = u.indeks.read().map(|i| i.say()).unwrap_or(0);
    let d = DurumCevap { taraniyor: u.durum.taraniyor.load(Ordering::Relaxed), sayi: u.durum.sayac.load(Ordering::Relaxed), toplam };
    let _ = app.emit("durum", d);
}

fn yeniden_tara_baslat(app: &AppHandle) {
    let u = app.state::<Uyg>();
    if u.durum.taraniyor.swap(true, Ordering::SeqCst) {
        u.durum.tekrar.store(true, Ordering::SeqCst);
        u.durum.iptal.store(true, Ordering::SeqCst);
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            let u = app.state::<Uyg>();
            u.durum.iptal.store(false, Ordering::SeqCst);
            u.durum.tekrar.store(false, Ordering::SeqCst);
            u.durum.sayac.store(0, Ordering::SeqCst);
            let ayar = u.ayar.lock().unwrap().clone();
            let kokler = etkin_kokler(&ayar);
            let haric = Haric::yeni(&ayar.haric, ayar.gizli_dahil);
            *u.izleyici.lock().unwrap() = None;

            let bitti = Arc::new(AtomicBool::new(false));
            {
                let (app2, b2) = (app.clone(), bitti.clone());
                std::thread::spawn(move || {
                    while !b2.load(Ordering::Relaxed) {
                        durum_gonder(&app2);
                        std::thread::sleep(Duration::from_millis(400));
                    }
                });
            }
            let yeni = tara(&kokler, &haric, &u.durum.sayac, &u.durum.iptal);
            if !u.durum.iptal.load(Ordering::SeqCst) {
                let eski = {
                    let mut g = u.indeks.write().unwrap();
                    std::mem::replace(&mut *g, yeni)
                };
                drop(eski);
                let _ = u.indeks.read().map(|i| i.kaydet(&u.indeks_yolu()));
                if let Ok(iz) = izle(u.indeks.clone(), kokler, haric, Arc::new(AtomicU64::new(0))) {
                    *u.izleyici.lock().unwrap() = Some(iz);
                }
            }
            bitti.store(true, Ordering::Relaxed);
            if u.durum.tekrar.load(Ordering::SeqCst) {
                continue;
            }
            u.durum.taraniyor.store(false, Ordering::SeqCst);
            durum_gonder(&app);
            break;
        }
    });
}

/// Açılışta kayıtlı indeks varsa tam tarama yerine yalnız değişen klasörleri yeniler (arama ilk saniyeden çalışır).
fn acilis_guncelle(app: &AppHandle) {
    let u = app.state::<Uyg>();
    if u.indeks.read().map(|i| i.say() < 1000).unwrap_or(true) {
        yeniden_tara_baslat(app);
        return;
    }
    if u.durum.taraniyor.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let u = app.state::<Uyg>();
        let t0 = std::time::Instant::now();
        let ayar = u.ayar.lock().unwrap().clone();
        let kokler = etkin_kokler(&ayar);
        let haric = Haric::yeni(&ayar.haric, ayar.gizli_dahil);
        let liste = u.indeks.read().map(|i| i.degisen_klasorler(&kokler)).unwrap_or_default();
        let n = liste.len();
        if n > 0 {
            if let Ok(mut g) = u.indeks.write() {
                g.degisenleri_uygula(&liste, &haric);
                g.gerekirse_sikistir();
            }
            let _ = u.indeks.read().map(|i| i.kaydet(&u.indeks_yolu()));
        }
        if std::env::var("TARA_HATA").is_ok() {
            eprintln!("açılış güncellemesi: {} klasör değişmiş, {:.1} sn", n, t0.elapsed().as_secs_f64());
        }
        if let Ok(iz) = izle(u.indeks.clone(), kokler, haric, Arc::new(AtomicU64::new(0))) {
            *u.izleyici.lock().unwrap() = Some(iz);
        }
        u.durum.taraniyor.store(false, Ordering::SeqCst);
        durum_gonder(&app);
    });
}

/// Windows görev çubuğu açık temada mı (SystemUsesLightTheme).
#[cfg(windows)]
fn gorev_cubugu_acik() -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "SystemUsesLightTheme"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("0x1"))
        .unwrap_or(false)
}

/// Tepsi simgesi: arka plansız mercek. Windows'ta görev çubuğu temasına göre beyaz/koyu, macOS'ta şablon (sistem renklendirir).
fn tepsi_ikonu(acik_tema: bool) -> Option<tauri::image::Image<'static>> {
    #[cfg(target_os = "macos")]
    {
        let _ = acik_tema;
        tauri::image::Image::from_bytes(include_bytes!("../icons/tray-template.png")).ok()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let b: &[u8] = if acik_tema { include_bytes!("../icons/tray-dark.png") } else { include_bytes!("../icons/tray-white.png") };
        tauri::image::Image::from_bytes(b).ok()
    }
}

fn goster(app: &AppHandle) {
    goster_ile(app, "");
}

/// Pencereyi öne getirir; metin doluysa arama kutusuna yazar, boşsa kutudaki aramaya dokunmaz.
fn goster_ile(app: &AppHandle, metin: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = app.emit("odak-ara", metin);
    }
}

fn kisayol_kaydet(app: &AppHandle, k: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if k.is_empty() {
        return Ok(());
    }
    let sc: Shortcut = k.parse().map_err(|_| "Bu tuş birleşimi kısayol olarak kullanılamaz.".to_string())?;
    gs.register(sc).map_err(|e| {
        if e.to_string().contains("already registered") {
            "Bu kısayol başka bir program tarafından kullanılıyor. Başka bir kısayol seçin.".to_string()
        } else {
            "Kısayol kaydedilemedi. Başka bir kısayol seçin.".to_string()
        }
    })
}

#[tauri::command]
fn get_ayar(u: State<Uyg>) -> Ayar {
    u.ayar.lock().unwrap().clone()
}

#[tauri::command]
fn set_ayar(app: AppHandle, u: State<Uyg>, ayar: Ayar) -> Result<Ayar, String> {
    let eski = u.ayar.lock().unwrap().clone();
    let tarama_degisti = eski.kokler != ayar.kokler
        || eski.kokler_ayarli != ayar.kokler_ayarli
        || eski.haric != ayar.haric
        || eski.gizli_dahil != ayar.gizli_dahil;
    if eski.start_at_login != ayar.start_at_login {
        let al = app.autolaunch();
        let _ = if ayar.start_at_login { al.enable() } else { al.disable() };
    }
    u.ayar_kaydet(&ayar);
    *u.ayar.lock().unwrap() = ayar.clone();
    if tarama_degisti {
        yeniden_tara_baslat(&app);
    }
    Ok(ayar)
}

#[tauri::command]
fn kisayol_ata(app: AppHandle, u: State<Uyg>, kisayol: String) -> Result<Ayar, String> {
    let eski = u.ayar.lock().unwrap().kisayol.clone();
    if let Err(e) = kisayol_kaydet(&app, &kisayol) {
        let _ = kisayol_kaydet(&app, &eski);
        return Err(e);
    }
    u.kisayol_hata.lock().unwrap().clear();
    let mut a = u.ayar.lock().unwrap();
    a.kisayol = kisayol;
    u.ayar_kaydet(&a);
    Ok(a.clone())
}

/// Sürükle-bırak önizleme simgesi (uygulama veri klasörüne yazılır).
#[tauri::command]
fn surukle_ikon(u: State<Uyg>) -> String {
    let p = u.dizin.join("surukle.png");
    if !p.exists() {
        let _ = std::fs::write(&p, include_bytes!("../icons/32x32.png"));
    }
    p.to_string_lossy().into_owned()
}

#[tauri::command]
fn pencere_gizle(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

/// Dosya ve klasörleri geri dönüşüm kutusuna taşır; başarısız olanların yolunu döndürür.
#[tauri::command]
fn cope_at(yollar: Vec<String>) -> Vec<String> {
    yollar.into_iter().filter(|y| trash::delete(y).is_err()).collect()
}

#[tauri::command]
fn kisayol_hata(u: State<Uyg>) -> String {
    u.kisayol_hata.lock().unwrap().clone()
}

#[tauri::command]
fn suruculer_listesi(u: State<Uyg>) -> Vec<SurucuAyar> {
    let a = u.ayar.lock().unwrap().clone();
    suruculer()
        .into_iter()
        .map(|s| {
            let acik = if a.kokler_ayarli {
                a.kokler.iter().any(|k| k.acik && k.yol.eq_ignore_ascii_case(&s.yol))
            } else {
                s.tur == "sabit"
            };
            SurucuAyar { s, acik }
        })
        .collect()
}

#[tauri::command]
async fn ara(u: State<'_, Uyg>, sorgu: Sorgu) -> Result<SorguCevabi, String> {
    let indeks = u.indeks.clone();
    tauri::async_runtime::spawn_blocking(move || indeks.read().map_err(|e| e.to_string())?.ara(&sorgu))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn durum(u: State<Uyg>) -> DurumCevap {
    DurumCevap {
        taraniyor: u.durum.taraniyor.load(Ordering::Relaxed),
        sayi: u.durum.sayac.load(Ordering::Relaxed),
        toplam: u.indeks.read().map(|i| i.say()).unwrap_or(0),
    }
}

#[tauri::command]
fn yeniden_tara(app: AppHandle) {
    yeniden_tara_baslat(&app);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UygBilgi {
    version: String,
    platform: String,
    ayar_dosyasi: String,
    indeks_boyutu: u64,
}

#[tauri::command]
fn uyg_bilgi(app: AppHandle, u: State<Uyg>) -> UygBilgi {
    UygBilgi {
        version: app.package_info().version.to_string(),
        platform: std::env::consts::OS.into(),
        ayar_dosyasi: u.ayar_yolu().to_string_lossy().into_owned(),
        indeks_boyutu: std::fs::metadata(u.indeks_yolu()).map(|m| m.len()).unwrap_or(0),
    }
}

pub fn run() {
    let gizli_basla = std::env::args().any(|a| a == "--gizli");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _a, _c| goster(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_drag::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--gizli"])))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _sc, ev| {
                    if ev.state == ShortcutState::Pressed {
                        goster(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let dizin = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("tara"));
            let ayar: Ayar = std::fs::read_to_string(dizin.join("ayarlar.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            let mut ayar: Ayar = ayar;
            // 0.1.0 varsayılan hariç listesi (node_modules, .git…) 1,5 milyon öğeyi dışarıda bırakıyordu; eski varsayılanı yeniye taşı.
            const ESKI: [&str; 4] = ["node_modules", ".git", "target", r"C:\Windows\WinSxS"];
            if !ayar.haric.is_empty() && ayar.haric.iter().all(|h| ESKI.contains(&h.as_str())) {
                ayar.haric = varsayilan_haric();
                ayar.gizli_dahil = true;
            }
            let giris_gecis = !ayar.giris_ilk;
            if giris_gecis {
                ayar.start_at_login = true;
                ayar.giris_ilk = true;
            }
            if ayar.kisayol == "Alt+F" {
                ayar.kisayol = "Shift+F".into(); // 0.1.0 varsayılanı
            }
            let indeks = Indeks::yukle(&dizin.join("indeks.bin")).unwrap_or_default();
            let kisayol = ayar.kisayol.clone();
            let tr = ayar.language != "en";
            app.manage(Uyg {
                indeks: Arc::new(RwLock::new(indeks)),
                ayar: Mutex::new(ayar),
                durum: Arc::new(Durum {
                    taraniyor: AtomicBool::new(false),
                    tekrar: AtomicBool::new(false),
                    sayac: AtomicU64::new(0),
                    iptal: AtomicBool::new(false),
                    degisim: AtomicU64::new(0),
                }),
                izleyici: Mutex::new(None),
                dizin,
                kisayol_hata: Mutex::new(String::new()),
            });
            let handle = app.handle().clone();
            // Girişte başlat: ayar açıksa kaydı her açılışta yeniden yaz (güncelleme/yeniden kurulum silebilir).
            {
                let u = handle.state::<Uyg>();
                let a = u.ayar.lock().unwrap().clone();
                if a.start_at_login {
                    let _ = handle.autolaunch().enable();
                }
                if giris_gecis {
                    u.ayar_kaydet(&a);
                }
            }
            // Küçük ekranda pencere ekrana sığsın (varsayılan 1280×760).
            if let Some(w) = handle.get_webview_window("main") {
                if let (Ok(Some(m)), Ok(b)) = (w.current_monitor(), w.outer_size()) {
                    let ms = m.size();
                    let (gw, gh) = (ms.width as f64 * 0.92, ms.height as f64 * 0.92);
                    if b.width as f64 > gw || b.height as f64 > gh {
                        let _ = w.set_size(tauri::PhysicalSize::new((b.width as f64).min(gw) as u32, (b.height as f64).min(gh) as u32));
                        let _ = w.center();
                    }
                }
            }
            if let Err(e) = kisayol_kaydet(&handle, &kisayol) {
                *handle.state::<Uyg>().kisayol_hata.lock().unwrap() = e;
            }

            let ac = MenuItem::with_id(app, "ac", if tr { "Aç" } else { "Open" }, true, None::<&str>)?;
            let cik = MenuItem::with_id(app, "cik", if tr { "Çık" } else { "Quit" }, true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&ac, &cik])?;
            let mut tray = TrayIconBuilder::with_id("main")
                .tooltip("tAra")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "ac" => goster(app),
                    "cik" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|t, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        goster(t.app_handle());
                    }
                });
            #[cfg(windows)]
            let acik_baslangic = gorev_cubugu_acik();
            #[cfg(not(windows))]
            let acik_baslangic = false;
            if let Some(ic) = tepsi_ikonu(acik_baslangic).or_else(|| app.default_window_icon().cloned()) {
                tray = tray.icon(ic);
            }
            #[cfg(target_os = "macos")]
            {
                tray = tray.icon_as_template(true);
            }
            tray.build(app)?;
            // Windows: görev çubuğu teması değişince simgeyi yenile.
            #[cfg(windows)]
            {
                let h3 = handle.clone();
                std::thread::spawn(move || {
                    let mut son = acik_baslangic;
                    loop {
                        std::thread::sleep(Duration::from_secs(5));
                        let simdi = gorev_cubugu_acik();
                        if simdi != son {
                            son = simdi;
                            if let (Some(t), Some(ic)) = (h3.tray_by_id("main"), tepsi_ikonu(simdi)) {
                                let _ = t.set_icon(Some(ic));
                            }
                        }
                    }
                });
            }

            if !gizli_basla {
                goster(&handle);
            }
            acilis_guncelle(&handle);
            #[cfg(windows)]
            boru::baslat(handle.clone());

            // Değişen indeksi 10 dakikada bir diske yaz.
            let h2 = handle.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(600));
                let u = h2.state::<Uyg>();
                if !u.durum.taraniyor.load(Ordering::Relaxed) {
                    if let Ok(i) = u.indeks.read() {
                        let _ = i.kaydet(&u.indeks_yolu());
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|w, ev| {
            if let WindowEvent::CloseRequested { api, .. } = ev {
                let tepsi = w.app_handle().state::<Uyg>().ayar.lock().map(|a| a.kapatinca_tepsi).unwrap_or(true);
                if tepsi {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_ayar,
            set_ayar,
            kisayol_ata,
            kisayol_hata,
            pencere_gizle,
            surukle_ikon,
            cope_at,
            suruculer_listesi,
            ara,
            durum,
            yeniden_tara,
            uyg_bilgi
        ])
        .build(tauri::generate_context!())
        .expect("tAra başlatılamadı")
        .run(|app, ev| {
            if let tauri::RunEvent::Exit = ev {
                let u = app.state::<Uyg>();
                if !u.durum.taraniyor.load(Ordering::Relaxed) {
                    if let Ok(i) = u.indeks.read() {
                        let _ = i.kaydet(&u.indeks_yolu());
                    }
                }
            }
        });
}
