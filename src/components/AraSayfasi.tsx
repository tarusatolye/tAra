import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { File, Folder, Info, Search, SearchX, Settings } from "lucide-react";
import { ara, dosyaAc, klasordeGoster, suruculer } from "../api/tauri";
import { t, type Anahtar } from "../i18n";
import type { Ayar, Sonuc, Sorgu, Surucu } from "../types/app";
import { BosDurum, SimgeDugmesi } from "./ayarlar";

const SATIR = 20;
const SAYFA = 500;
const TURLER: Array<[string, Anahtar]> = [
  ["hepsi", "tumu"], ["klasor", "klasor"], ["belge", "belge"], ["resim", "resim"], ["ses", "ses"], ["video", "video"], ["arsiv", "arsiv"], ["kod", "kod"]
];
const MB = 1024 * 1024;

function katla(s: string): string {
  let o = "";
  for (const c of s) {
    if ("İIıi".includes(c)) o += "i";
    else if ("Çç".includes(c)) o += "c";
    else if ("Ğğ".includes(c)) o += "g";
    else if ("Öö".includes(c)) o += "o";
    else if ("Şş".includes(c)) o += "s";
    else if ("Üü".includes(c)) o += "u";
    else { const k = c.toLowerCase(); o += k.length === c.length ? k : c; }
  }
  return o;
}

export function boyutYaz(b: number): string {
  if (b < 1024) return `${b} B`;
  const u = ["KB", "MB", "GB", "TB"];
  let v = b / 1024, i = 0;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toLocaleString("tr-TR", { maximumFractionDigits: v < 10 ? 1 : 0 })} ${u[i]}`;
}

const tarihYaz = (s: number) =>
  s ? new Date(s * 1000).toLocaleString("tr-TR", { day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" }) : "";

function vurgula(ad: string, terimler: string[]): React.ReactNode {
  if (terimler.length === 0) return ad;
  const k = katla(ad);
  const aralik: Array<[number, number]> = [];
  for (const t of terimler) {
    let bas = 0;
    for (;;) {
      const p = k.indexOf(t, bas);
      if (p < 0) break;
      aralik.push([p, p + t.length]);
      bas = p + t.length;
    }
  }
  if (aralik.length === 0 || k.length !== ad.length) return ad;
  aralik.sort((a, b) => a[0] - b[0]);
  const birlesik: Array<[number, number]> = [];
  for (const r of aralik) {
    const son = birlesik[birlesik.length - 1];
    if (son && r[0] <= son[1]) son[1] = Math.max(son[1], r[1]);
    else birlesik.push([r[0], r[1]]);
  }
  const out: React.ReactNode[] = [];
  let i = 0;
  birlesik.forEach(([a, b], n) => {
    if (a > i) out.push(ad.slice(i, a));
    out.push(<mark key={n}>{ad.slice(a, b)}</mark>);
    i = b;
  });
  if (i < ad.length) out.push(ad.slice(i));
  return out;
}

const Sec: React.FC<{ deger: string; onDegis: (v: string) => void; etiket: string; secenekler: { value: string; label: string }[] }> = ({ deger, onDegis, etiket, secenekler }) => (
  <select className={`ara-chip ara-sel${deger !== secenekler[0].value ? " is-acik" : ""}`} value={deger} aria-label={etiket} title={etiket} onChange={(e) => onDegis(e.target.value)}>
    {secenekler.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
  </select>
);

interface Props { ayar: Ayar; odak: number; indeksleniyor: boolean; toplamOge: number; onAyarlar: () => void; onHakkinda: () => void }

export const AraSayfasi: React.FC<Props> = ({ ayar, odak, indeksleniyor, toplamOge, onAyarlar, onHakkinda }) => {
  const dil = ayar.language;
  const [metin, setMetin] = useState("");
  const [harf, setHarf] = useState(ayar.buyukKucukVarsayilan);
  const [sozcuk, setSozcuk] = useState(false);
  const [yolda, setYolda] = useState(ayar.yoldaVarsayilan);
  const [duzenli, setDuzenli] = useState(false);
  const [tur, setTur] = useState("hepsi");
  const [boyut, setBoyut] = useState("0");
  const [tarih, setTarih] = useState("0");
  const [kok, setKok] = useState("");
  const [liste, setListe] = useState<Surucu[]>([]);
  const [sirala, setSirala] = useState("ad");
  const [azalan, setAzalan] = useState(false);
  const [sonuclar, setSonuclar] = useState<Sonuc[]>([]);
  const [toplam, setToplam] = useState(0);
  const [ms, setMs] = useState<number | null>(null);
  const [hata, setHata] = useState("");
  const [secili, setSecili] = useState(0);
  const [kaydirma, setKaydirma] = useState(0);
  const [yukseklik, setYukseklik] = useState(400);
  const [menu, setMenu] = useState<{ x: number; y: number; i: number } | null>(null);
  const girdi = useRef<HTMLInputElement>(null);
  const kutu = useRef<HTMLDivElement>(null);
  const istek = useRef(0);
  const yukleniyor = useRef(false);

  useEffect(() => { void suruculer().then((l) => setListe(l.filter((s) => s.acik))); }, [ayar.kokler, ayar.koklerAyarli]);
  useEffect(() => { girdi.current?.focus(); girdi.current?.select(); }, [odak]);
  useEffect(() => {
    const el = kutu.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setYukseklik(el.clientHeight));
    ro.observe(el);
    setYukseklik(el.clientHeight);
    return () => ro.disconnect();
  }, []);

  const sorguYap = useCallback((atla: number): Sorgu => {
    const simdi = Math.floor(Date.now() / 1000);
    const gun = 86400;
    const bugun = new Date(); bugun.setHours(0, 0, 0, 0);
    const yilBasi = new Date(bugun.getFullYear(), 0, 1);
    const s: Sorgu = { metin, buyukKucuk: harf, tamSozcuk: sozcuk, duzenli, yolda, tur, sirala, azalan, atla, sinir: SAYFA };
    if (boyut === "1") s.enCok = MB;
    if (boyut === "2") { s.enAz = MB; s.enCok = 100 * MB; }
    if (boyut === "3") { s.enAz = 100 * MB; s.enCok = 1024 * MB; }
    if (boyut === "4") s.enAz = 1024 * MB;
    if (tarih === "1") s.tarihBas = Math.floor(bugun.getTime() / 1000);
    if (tarih === "2") s.tarihBas = simdi - 7 * gun;
    if (tarih === "3") s.tarihBas = simdi - 30 * gun;
    if (tarih === "4") s.tarihBas = Math.floor(yilBasi.getTime() / 1000);
    if (kok) s.kok = kok;
    return s;
  }, [metin, harf, sozcuk, duzenli, yolda, tur, sirala, azalan, boyut, tarih, kok]);

  useEffect(() => {
    const id = ++istek.current;
    const z = window.setTimeout(() => {
      const t0 = performance.now();
      ara(sorguYap(0)).then((c) => {
        if (id !== istek.current) return;
        setSonuclar(c.sonuclar); setToplam(c.toplam); setMs(performance.now() - t0); setHata(""); setSecili(0);
        if (kutu.current) kutu.current.scrollTop = 0;
        setKaydirma(0);
      }).catch((e) => { if (id === istek.current) { setHata(String(e)); setSonuclar([]); setToplam(0); } });
    }, 25);
    return () => window.clearTimeout(z);
  }, [sorguYap, toplamOge]);

  // İndeks yenilenince (tarama bitince) aynı arama tazelenir: toplamOge değişimi yukarıdaki bağımlılıkla tetikler.

  const dahaYukle = useCallback(() => {
    if (yukleniyor.current || sonuclar.length >= toplam) return;
    yukleniyor.current = true;
    const id = istek.current;
    ara(sorguYap(sonuclar.length)).then((c) => {
      if (id === istek.current) setSonuclar((o) => [...o, ...c.sonuclar]);
    }).finally(() => { yukleniyor.current = false; });
  }, [sonuclar.length, toplam, sorguYap]);

  useEffect(() => {
    if (kaydirma + yukseklik > (sonuclar.length - 40) * SATIR) dahaYukle();
  }, [kaydirma, yukseklik, sonuclar.length, dahaYukle]);


  const terimler = useMemo(() => {
    if (duzenli) return [];
    return metin.split(/\s+/).filter((x) => x && !/[*?:\\/"]/.test(x)).map((x) => (harf ? x : katla(x)));
  }, [metin, duzenli, harf]);

  const sec = (i: number) => {
    const n = Math.max(0, Math.min(sonuclar.length - 1, i));
    setSecili(n);
    const el = kutu.current;
    if (el) {
      if (n * SATIR < el.scrollTop) el.scrollTop = n * SATIR;
      else if ((n + 1) * SATIR > el.scrollTop + el.clientHeight) el.scrollTop = (n + 1) * SATIR - el.clientHeight;
    }
  };
  const kopyala = (m: string) => void navigator.clipboard.writeText(m);
  const tusa = (e: React.KeyboardEvent) => {
    const s = sonuclar[secili];
    if (e.key === "ArrowDown") { e.preventDefault(); sec(secili + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); sec(secili - 1); }
    else if (e.key === "PageDown") { e.preventDefault(); sec(secili + 12); }
    else if (e.key === "PageUp") { e.preventDefault(); sec(secili - 12); }
    else if (e.key === "Enter" && s) { e.preventDefault(); if (e.ctrlKey) void klasordeGoster(s.yol); else void dosyaAc(s.yol); }
    else if (e.key === "c" && e.ctrlKey && s && girdi.current?.selectionStart === girdi.current?.selectionEnd) { kopyala(s.yol); }
    else if (e.key === "Escape") { setMenu(null); }
  };

  const baslik = (anahtar: string, ad: Anahtar, sag = false) => (
    <button type="button" className={`ara-baslik-dugme${sag ? " ara-sag" : ""}`} onClick={() => { if (sirala === anahtar) setAzalan(!azalan); else { setSirala(anahtar); setAzalan(anahtar === "boyut" || anahtar === "tarih"); } }}>
      {t(dil, ad)}{sirala === anahtar ? (azalan ? " ▾" : " ▴") : ""}
    </button>
  );

  const ilk = Math.max(0, Math.floor(kaydirma / SATIR) - 5);
  const son = Math.min(sonuclar.length, Math.ceil((kaydirma + yukseklik) / SATIR) + 5);
  const chip = (acik: boolean, set: (b: boolean) => void, ad: string, ipucu: string, mono = true) => (
    <button type="button" className={`ara-chip${mono ? " mono" : ""}${acik ? " is-acik" : ""}`} title={ipucu} aria-pressed={acik} onClick={() => set(!acik)}>{ad}</button>
  );
  const kokSecenekleri = [{ value: "", label: t(dil, "surucu") }, ...liste.map((s) => ({ value: s.yol, label: `${s.yol}  ${s.ad}`.trim() }))];

  return (
    <div className="ara-sayfa" onClick={() => setMenu(null)} onKeyDown={tusa}>
      <div className="ara-ust">
      <div className="ara-kutu">
        <Search size={18} aria-hidden="true" />
        <input ref={girdi} value={metin} onChange={(e) => setMetin(e.target.value)} placeholder={t(dil, "placeholder")} aria-label={t(dil, "menuAra")} spellCheck={false} autoFocus />
        <span className="ara-sayi">{hata ? "!" : `${toplam.toLocaleString("tr-TR")} ${t(dil, "sonuc")}${ms !== null ? ` · ${ms < 10 ? ms.toFixed(1) : Math.round(ms)} ms` : ""}`}</span>
      </div>
        <SimgeDugmesi simge={Settings} etiket={t(dil, "menuAyarlar")} onClick={onAyarlar} />
        <SimgeDugmesi simge={Info} etiket={t(dil, "menuHakkinda")} onClick={onHakkinda} />
      </div>
      <div className="ara-suzgec">
        {chip(harf, setHarf, "Aa", t(dil, "chipHarf"))}
        {chip(sozcuk, setSozcuk, "“ab”", t(dil, "chipSozcuk"))}
        {chip(yolda, setYolda, "Yol", t(dil, "chipYol"))}
        {chip(duzenli, setDuzenli, ".*", t(dil, "chipDuzenli"))}
        <span className="ara-ayrac" />
        {TURLER.map(([k, ad]) => (
          <button key={k} type="button" className={`ara-chip${tur === k ? " is-acik" : ""}`} onClick={() => setTur(k)}>{t(dil, ad)}</button>
        ))}
        <span className="ara-ayrac" />
        <Sec deger={boyut} onDegis={setBoyut} etiket={t(dil, "boyut")} secenekler={[
          { value: "0", label: t(dil, "boyut") }, { value: "1", label: t(dil, "b1") }, { value: "2", label: t(dil, "b2") }, { value: "3", label: t(dil, "b3") }, { value: "4", label: t(dil, "b4") }]} />
        <Sec deger={tarih} onDegis={setTarih} etiket={t(dil, "tarih")} secenekler={[
          { value: "0", label: t(dil, "tarih") }, { value: "1", label: t(dil, "t1") }, { value: "2", label: t(dil, "t2") }, { value: "3", label: t(dil, "t3") }, { value: "4", label: t(dil, "t4") }]} />
        {liste.length > 1 && <Sec deger={kok} onDegis={setKok} etiket={t(dil, "surucu")} secenekler={kokSecenekleri} />}
      </div>
      <div className="ara-liste">
        <div className="ara-satir ara-bas">
          {baslik("ad", "colAd")}{baslik("yol", "colYol")}{baslik("boyut", "colBoyut", true)}{baslik("tarih", "colTarih")}
        </div>
        <div className="ara-govde" ref={kutu} onScroll={(e) => setKaydirma(e.currentTarget.scrollTop)}>
          {hata ? <BosDurum simge={SearchX} baslik={t(dil, "bosBaslik")} aciklama={hata} />
            : sonuclar.length === 0 ? (
              <BosDurum simge={indeksleniyor ? Search : SearchX} baslik={indeksleniyor && toplamOge === 0 ? t(dil, "indeksleniyor") + "…" : t(dil, "bosBaslik")} aciklama={indeksleniyor && toplamOge === 0 ? t(dil, "hazirlaniyor") : t(dil, "bosAciklama")} />
            ) : (
              <div style={{ height: sonuclar.length * SATIR, position: "relative" }}>
                {sonuclar.slice(ilk, son).map((s, k) => {
                  const i = ilk + k;
                  return (
                    <div
                      key={s.yol + i}
                      className={`ara-satir${i === secili ? " is-secili" : ""}`}
                      style={{ position: "absolute", top: i * SATIR, left: 0, right: 0 }}
                      onClick={(e) => { e.stopPropagation(); setSecili(i); setMenu(null); }}
                      onDoubleClick={() => void dosyaAc(s.yol)}
                      onContextMenu={(e) => { e.preventDefault(); setSecili(i); setMenu({ x: e.clientX, y: e.clientY, i }); }}
                    >
                      <span className="ara-ad">{s.klasor ? <Folder size={14} aria-hidden="true" /> : <File size={14} aria-hidden="true" />}<span>{vurgula(s.ad, terimler)}</span></span>
                      <span className="ara-yol" title={s.klasorYolu}>{s.klasorYolu}</span>
                      <span className="ara-sag">{s.klasor ? "" : boyutYaz(s.boyut)}</span>
                      <span className="ara-tarih">{tarihYaz(s.tarih)}</span>
                    </div>
                  );
                })}
              </div>
            )}
        </div>
        <div className="ara-ipucu">
          <span><kbd>↑</kbd> <kbd>↓</kbd> {t(dil, "ipGez")}</span>
          <span><kbd>Enter</kbd> {t(dil, "ipAc")}</span>
          <span><kbd>Ctrl</kbd>+<kbd>Enter</kbd> {t(dil, "ipKlasorde")}</span>
          <span><kbd>Ctrl</kbd>+<kbd>C</kbd> {t(dil, "ipKopyala")}</span>
          <span>{t(dil, "ipMenu")}</span>
        </div>
      </div>
      {menu && sonuclar[menu.i] && (
        <div className="ara-menu" style={{ left: Math.min(menu.x, window.innerWidth - 220), top: Math.min(menu.y, window.innerHeight - 140) }} onClick={(e) => e.stopPropagation()}>
          <button type="button" onClick={() => { void dosyaAc(sonuclar[menu.i].yol); setMenu(null); }}>{t(dil, "menuAc")}</button>
          <button type="button" onClick={() => { void klasordeGoster(sonuclar[menu.i].yol); setMenu(null); }}>{t(dil, "menuKlasorde")}</button>
          <button type="button" onClick={() => { kopyala(sonuclar[menu.i].yol); setMenu(null); }}>{t(dil, "menuYol")}</button>
          <button type="button" onClick={() => { kopyala(sonuclar[menu.i].klasorYolu); setMenu(null); }}>{t(dil, "menuKlasorYolu")}</button>
        </div>
      )}
    </div>
  );
};
