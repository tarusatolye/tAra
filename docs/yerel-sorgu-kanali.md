# Yerel sorgu kanalı (Windows)

tAra açıkken aynı bilgisayardaki programlar indekste arama yapabilir. Kanal ağa açılmaz, dosya açmaz, taşımaz, silmez.

- Ad: `\\.\pipe\tara-ara-<Windows oturum numarası>`
- Bağlantı başına bir istek ve bir yanıt. İkisi de UTF-8, tek satır JSON; satır `\n` ile biter. İstek en çok 4096 bayt; `metin` en çok 256 karakter ve 8 sözcük.
- Kanaldan aynı anda tek arama yapılır; sıra 1 saniyede gelmezse `mesgul` döner. Her tuşta değil, kısa bir beklemeyle sorun.
- Aramanın kendisi için süre sınırı yoktur; bağlanan program kendi süresini koymalıdır.
- tAra kapalıysa boru yoktur, bağlanma hemen «bulunamadı» ile biter.
- tAra yönetici olarak ve `TARA_MFT` ile çalışıyorsa, sonuçlarda kullanıcının açamayacağı dosya adları da çıkabilir.
- Bağlanan program, borunun sahibinin kendi kullanıcısı olduğunu denetlemelidir.

Arama (en yeni dosya önce, `sinir` verilmezse 20, en çok 50 sonuç):

```json
{"surum":1,"islem":"ara","metin":"örnek konut","sinir":20}
{"surum":1,"toplam":2,"sonuclar":[{"ad":"…","yol":"…","klasorYolu":"…","boyut":0,"tarih":0,"klasor":false}]}
```

tAra penceresini bir aramayla açma (süzgeçler sıfırlanır):

```json
{"surum":1,"islem":"goster","metin":"örnek konut"}
{"surum":1}
```

Hata yanıtı: `{"surum":1,"hata":"istek"}`. Değerler: `istek` (bozuk, yarım ya da sınırı aşan istek), `surum`, `islem`, `arama`, `mesgul`.
