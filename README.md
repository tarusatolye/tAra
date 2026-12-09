# tAra

macOS ve Windows için dosya ve klasör adlarını indeksleyip anında arayan, açık kaynaklı masaüstü uygulaması (Tauri 2 · Rust + React/TypeScript). Windows'taki «Everything» aracına alternatiftir. Her şey cihazda çalışır; ağa veri gitmez.

## Ne yapar

- **Anlık arama:** yazdıkça sonuç gelir. Alt dize, joker (`*`, `?`), düzenli ifade, tam sözcük, büyük/küçük harf, yolda arama; `ext:pdf;docx` uzantı süzgeci.
- **Süzgeçler:** tür (klasör, belge, resim, ses, video, arşiv, kod), boyut, tarih, sürücü.
- **Türkçe uyumlu:** `İ/ı/I/i`, `ç ğ ö ş ü` farkı aramayı bozmaz.
- **İndeks:** bellekte tutulur, diske yazılır; açılışta hemen kullanılır, arka planda tazelenir. Değişiklikler Windows'ta `ReadDirectoryChangesW`, macOS'ta FSEvents ile izlenir.
- **Sessiz:** tepsi simgesi, genel kısayol (varsayılan `Alt+F`), Windows ile başlat.

## Gizlilik

Yalnız ad, boyut ve tarih tutulur; dosya içeriği okunmaz. İndeks bu bilgisayardan çıkmaz.

## Geliştirme

```
npm install
npm run tauri dev
```

Çekirdek (`src-tauri/cekirdek`) arayüzden bağımsızdır: `cd src-tauri/cekirdek && cargo test`.

Windows'ta Rust GNU araç zinciri Türkçe karakterli yolda derleyemez; derlemeyi ASCII bir yolda yapın.

## Lisans

MIT. Kullanım sözleşmesi: [KULLANIM-SOZLESMESI.md](KULLANIM-SOZLESMESI.md).
