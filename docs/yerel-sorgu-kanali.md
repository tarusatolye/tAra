# Yerel sorgu kanalı (Windows)

tAra açıkken aynı bilgisayardaki programlar indekste arama yapabilir. Kanal ağa açılmaz, dosya açmaz, taşımaz, silmez.

- Ad: `\\.\pipe\tara-ara-<Windows oturum numarası>`
- Bağlantı başına bir istek ve bir yanıt. İkisi de UTF-8, tek satır JSON; satır `\n` ile biter. İstek en çok 4096 bayt.
- Bağlanan program, borunun sahibinin kendi kullanıcısı olduğunu denetlemelidir.

Arama (en yeni dosya önce, `sinir` verilmezse 20, en çok 50 sonuç):

```json
{"surum":1,"islem":"ara","metin":"örnek konut","sinir":20}
{"surum":1,"toplam":2,"sonuclar":[{"ad":"…","yol":"…","klasorYolu":"…","boyut":0,"tarih":0,"klasor":false}]}
```

tAra penceresini bir aramayla açma:

```json
{"surum":1,"islem":"goster","metin":"örnek konut"}
{"surum":1}
```

Hata yanıtı: `{"surum":1,"hata":"istek"}`. Değerler: `istek`, `surum`, `islem`, `arama`.
