//! Bu bilgisayardaki öteki uygulamalar için arama kanalı (Windows adlandırılmış borusu).
//! Ad: `\\.\pipe\tara-ara-<oturum>`. Ağdan bağlanılamaz; varsayılan Windows izinleriyle başka kullanıcı istek yazamaz.
//! Kanal yalnız okur: dosya açmaz, taşımaz, silmez.
use crate::{goster_ile, Uyg};
use std::sync::Mutex;
use std::time::Duration;
use tara_cekirdek::kanal::{gecersiz, yanitla, AZAMI_ISTEK};
use tauri::{AppHandle, Manager};
use tokio::io::{copy, sink, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tokio::time::{sleep, timeout};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;

const AZAMI_BAGLANTI: usize = 8;
/// Kanaldan aynı anda tek arama: kullanıcının kendi araması beklemesin.
static KAPI: Mutex<()> = Mutex::new(());

fn ad() -> Option<String> {
    let mut o = 0u32;
    // SAFETY: `o` çağrı boyunca geçerli bir u32'dir.
    unsafe { ProcessIdToSessionId(std::process::id(), &mut o) }.ok()?;
    Some(format!(r"\\.\pipe\tara-ara-{o}"))
}

fn ac(ad: &str, ilk: bool) -> std::io::Result<NamedPipeServer> {
    ServerOptions::new().first_pipe_instance(ilk).reject_remote_clients(true).max_instances(AZAMI_BAGLANTI).create(ad)
}

pub fn baslat(app: AppHandle) {
    let Some(ad) = ad() else { return };
    tauri::async_runtime::spawn(async move {
        // Ad başkasındaysa kanal açılmaz; tAra'nın kendi araması etkilenmez.
        let mut sunucu = match ac(&ad, true) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("yerel sorgu kanalı açılamadı: {e}");
                return;
            }
        };
        loop {
            let bagli = sunucu.connect().await.is_ok();
            if !bagli {
                sleep(Duration::from_millis(100)).await;
            }
            // Sıradaki bağlantının ucu, bu bağlantı bırakılmadan açılır; ad hiç boşta kalmaz.
            let sonraki = loop {
                match ac(&ad, false) {
                    Ok(s) => break s,
                    Err(_) => sleep(Duration::from_millis(100)).await,
                }
            };
            let su_an = std::mem::replace(&mut sunucu, sonraki);
            if bagli {
                tauri::async_runtime::spawn(hizmet(app.clone(), su_an));
            }
        }
    });
}

async fn hizmet(app: AppHandle, boru: NamedPipeServer) {
    let mut boru = BufReader::new(boru);
    let mut satir = Vec::new();
    let mut sinirli = (&mut boru).take(AZAMI_ISTEK as u64);
    let okuma = sinirli.read_until(b'\n', &mut satir);
    let tam = matches!(timeout(Duration::from_secs(2), okuma).await, Ok(Ok(_))) && satir.last() == Some(&b'\n');
    let yanit = tauri::async_runtime::spawn_blocking(move || {
        if !tam {
            return gecersiz();
        }
        let indeks = app.state::<Uyg>().indeks.clone();
        yanitla(&satir, &KAPI, |s| indeks.read().map_err(|e| e.to_string())?.ara(s), |m| goster_ile(&app, m))
    })
    .await;
    let Ok(yanit) = yanit else { return };
    let gonder = async {
        boru.write_all(yanit.as_bytes()).await?;
        boru.flush().await?;
        // Karşı taraf yanıtı okuyup kapatana kadar bekle; erken kapatmak yanıtı düşürebilir. Fazla gelen bayt atılır.
        copy(&mut boru, &mut sink()).await.map(|_| ())
    };
    let _ = timeout(Duration::from_secs(2), gonder).await;
}
