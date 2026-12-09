# tAra: tasarım (onaylandı 2026-12-09)

Everything alternatifi; macOS + Windows, dosya/klasör adı indeksleyip anında arar. MIT, açık kaynak. Tauri 2 + Rust + React/TS, ortak Tarus kabuğu. Taslak: `taslak/tara-taslak.html`.

## İndeks
- Windows: varsayılan yöneticisiz tam dizin taraması + ReadDirectoryChangesW. İsteğe bağlı «hızlı kip»: tek seferlik yönetici onayıyla küçük hizmet, MFT + USN günlüğü (`usn-journal-rs`, MIT). NTFS dışı/ağ sürücüleri: aralıklı tarama.
- macOS: ilk tarama + FSEvents (`notify`). Spotlight'a bağımlı değil. Tam Disk Erişimi izni gerekir.
- Saklama: bellekte kompakt diziler, diske ikili dosya; açılışta hemen yüklenir. Hedef 1 milyon öğe ≈ 100–150 MB.
- Yalnız ad, boyut, tarih; içerik okunmaz; ağa veri gitmez.

## Arama
Alt dize, joker (`*`, `?`), düzenli ifade, tam sözcük, büyük/küçük harf, yolda ara; tür/uzantı/boyut/tarih/sürücü süzgeci; Türkçe harf eşleme.

## Lisanslar
usn-journal-rs MIT; notify CC0/Artistic-2.0; ignore/walkdir MIT/Unlicense; regex MIT/Apache-2.0. `ntfs-reader` lisansı doğrulanmadı. GPL kod kopyalanmaz.

## Açık
- Genel kısayol varsayılanı: Shift+F (kullanıcı kararı, 2026-12-09; ilk karar Alt+F idi).
- GitHub deposu `tarusatolye/tAra`: kullanıcı açılmasını söyleyene kadar açılmadı.
