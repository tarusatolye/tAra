<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/afis-koyu.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/readme/afis-acik.svg">
  <img alt="tAra — macOS ve Windows" src="docs/readme/afis-koyu.svg" width="100%">
</picture>

<p align="center">
  <a href="LICENSE"><img alt="Lisans: MIT" src="https://img.shields.io/github/license/tarusatolye/tAra?style=flat-square&color=c8b89a&labelColor=0c0b0a&label=lisans"></a>
  <img alt="Platform: macOS ve Windows" src="https://img.shields.io/badge/platform-macOS%20%C2%B7%20Windows-c8b89a?style=flat-square&labelColor=0c0b0a">
  <a href="https://github.com/tarusatolye/tAra/releases/latest"><img alt="Son sürüm" src="https://img.shields.io/github/v/release/tarusatolye/tAra?style=flat-square&color=c8b89a&labelColor=0c0b0a&label=s%C3%BCr%C3%BCm"></a>
</p>

**tAra**, macOS ve Windows için dosya ve klasör adlarını indeksleyip anında arayan, Tauri 2 tabanlı hafif bir masaüstü uygulamasıdır. Windows'taki «Everything» aracına alternatiftir. Her şey cihazda çalışır; ağa veri gitmez.

<table>
  <tr>
    <td width="50%"><img src="docs/readme/ekran-ara.png" alt="Ana pencere: anlık dosya arama"></td>
    <td width="50%"><img src="docs/readme/ekran-ayarlar.png" alt="Ayarlar: dil, tema, kısayol ve indeks"></td>
  </tr>
  <tr>
    <td align="center"><sub><b>01</b> · ARAMA</sub></td>
    <td align="center"><sub><b>02</b> · AYARLAR</sub></td>
  </tr>
</table>

### ◢ Ne yapar

- **Anlık arama:** yazdıkça sonuç gelir. Alt dize, joker (`*`, `?`), düzenli ifade, tam sözcük, büyük/küçük harf ve yolda arama; `ext:pdf;docx` uzantı süzgeci.
- **Süzgeçler:** tür (klasör, belge, resim, ses, video, arşiv, kod), boyut, tarih ve sürücü.
- **Türkçe uyumlu:** `İ/ı/I/i` ve `ç ğ ö ş ü` farkı aramayı bozmaz.
- **İndeks:** bellekte tutulur, diske yazılır; açılışta hemen kullanılır, arka planda tazelenir. Değişiklikler Windows'ta `ReadDirectoryChangesW`, macOS'ta FSEvents ile izlenir.
- **Sessiz çalışır:** tepsi simgesi, genel kısayol (varsayılan `Shift+F`) ve girişte başlatma.
- **Türkçe / English arayüz:** temalar Ayarlar'dan seçilir.

| Özellik | Windows | macOS |
|---|---|---|
| Anlık arama ve süzgeçler | ✓ | ✓ |
| Değişiklik izleme | ✓ (`ReadDirectoryChangesW`) | ✓ (FSEvents) |
| Genel kısayol | ✓ | ✓ |
| Girişte başlat | ✓ | ✓ |

### ◢ Kurulum

[**Son sürümü indir →**](https://github.com/tarusatolye/tAra/releases/latest)

- **macOS:** indirdiğiniz paketi açıp uygulamayı *Uygulamalar* klasörüne sürükleyin. İmzasız bir sürümde Gatekeeper uyarı verirse uygulamaya sağ tıklayıp «Aç»ı seçin.
- **Windows:** kurulum dosyasını çalıştırın. İmzasız bir sürümde SmartScreen uyarı verirse «Ek bilgi → Yine de çalıştır»ı seçin.

Güncellemeler uygulama içinden ya da [tHub](https://github.com/tarusatolye/tHub/releases/latest) üzerinden yapılır. Sürümler `A.B.C` biçimindedir ve [Releases](https://github.com/tarusatolye/tAra/releases) sayfasında yayımlanır.

<details>
<summary><b>Kaynaktan derleme</b></summary>

Node.js 20 ya da üstü, Rust (stable) ve macOS ya da Windows gerekir.

```bash
npm install
npm run tauri build
```

Çekirdek (`src-tauri/cekirdek`) arayüzden bağımsızdır: `cd src-tauri/cekirdek && cargo test`.

Windows'ta Rust GNU araç zinciri Türkçe karakterli yolda derleyemez; derlemeyi ASCII bir yolda yapın.

</details>

### ◢ Notlar ve sınırlar

- Yalnız dosya ve klasör adı, boyut ve tarih indekslenir; dosya içeriği okunmaz.
- Windows'ta aynı kullanıcının öteki programları indekste arama yapabilir ([yerel sorgu kanalı](docs/yerel-sorgu-kanali.md)). Kanal ağa açılmaz ve dosya değiştirmez.
- İndeks ve ayarlar yalnız bu bilgisayarda saklanır.
- Varsayılan kısayol `Shift+F` başka uygulamalarla çakışabilir; Ayarlar'dan değiştirilir.

### ◢ Lisans

[MIT](LICENSE) © 2026 Tarus. Kullanım koşulları ve sorumluluk reddi: [KULLANIM-SOZLESMESI.md](KULLANIM-SOZLESMESI.md).

---

<details>
<summary><b>English</b></summary>

**tAra** is a lightweight Tauri 2 desktop app for macOS and Windows that indexes file and folder names and searches them instantly, an alternative to Windows' "Everything". Substring, wildcard, regex, whole-word and path search with type, size, date and drive filters; Turkish-aware matching. Only names, sizes and dates are indexed, and nothing leaves your computer. Get it from [Releases](https://github.com/tarusatolye/tAra/releases/latest). MIT licensed.

</details>

<p align="center"><sub><a href="https://tarus.tr">tarus.tr</a> · <a href="mailto:bilgi@tarus.tr">bilgi@tarus.tr</a> · PAFTA 10 · ARA · ÇARŞAMBA, SAMSUN</sub></p>
