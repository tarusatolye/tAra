import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { File, Folder, Search, SearchX, Settings, Star, X } from "lucide-react";
import { ara, copeAt, disaSurukle, dosyaAc, klasordeGoster, pencereGizle, suruculer } from "../api/tauri";
import { t, type Anahtar } from "../i18n";
import type { Ayar, Kayitli, Sonuc, Sorgu, Sutunlar, Surucu } from "../types/app";
import { BosDurum, SimgeDugmesi } from "./ayarlar";

const SATIR = 20;
const SAYFA = 500;
const TURLER: Array<[string, Anahtar]> = [
  ["hepsi", "tumu"], ["klasor", "klasor"], ["belge", "belge"], ["resim", "resim"], ["ses", "ses"], ["video", "video"], ["arsiv", "arsiv"], ["kod", "kod"]
];
const MB = 1024 * 1024;
const VARSAYILAN_SUTUN: Sutunlar = { ad: 340, yol: 620, boyut: 90, tarih: 140, boyutGoster: true, tarihGoster: true };
const GECMIS_SINIR = 30;
const KAYIT_SINIR = 30;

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

type Menu = { x: number; y: number; tur: "satir" | "sutun" };

interface Props {
  ayar: Ayar; odak: number; disMetin: string; onDisMetin: () => void; indeksleniyor: boolean; toplamOge: number;
  onAyarlar: () => void; kaydet: (a: Ayar) => void;
}

export const AraSayfasi: React.FC<Props> = ({ ayar, odak, disMetin, onDisMetin, indeksleniyor, toplamOge, onAyarlar, kaydet }) => {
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
  const [secimler, setSecimler] = useState<Set<number>>(new Set([0]));
  const [kaydirma, setKaydirma] = useState(0);
  const [yukseklik, setYukseklik] = useState(400);
  const [menu, setMenu] = useState<Menu | null>(null);
  const [yenile, setYenile] = useState(0);
  const [acikGecmis, setAcikGecmis] = useState(false);
  const [sut, setSut] = useState<Sutunlar>({ ...VARSAYILAN_SUTUN, ...(ayar.sutunlar ?? {}) });
  const girdi = useRef<HTMLInputElement>(null);
  const kutu = useRef<HTMLDivElement>(null);
  const istek = useRef(0);
  const yukleniyor = useRef(false);
  const ayarRef = useRef(ayar);
  ayarRef.current = ayar;
  const sutRef = useRef(sut);
  sutRef.current = sut;
  const surukle = useRef<{ x: number; y: number; i: number } | null>(null);

  useEffect(() => { void suruculer().then((l) => setListe(l.filter((s) => s.acik))); }, [ayar.kokler, ayar.koklerAyarli]);
  // Dışarıdan gelen arama süzgeçsiz açılır; yoksa öteki uygulamada görünen sonuç burada çıkmayabilir.
  useEffect(() => {
    if (!disMetin) return;
    setHarf(false); setSozcuk(false); setYolda(false); setDuzenli(false);
    setTur("hepsi"); setBoyut("0"); setTarih("0"); setKok("");
    setMetin(disMetin); onDisMetin();
  }, [disMetin]);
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
        setSonuclar(c.sonuclar); setToplam(c.toplam); setMs(performance.now() - t0); setHata("");
        setSecili(0); setSecimler(new Set([0]));
        if (kutu.current) kutu.current.scrollTop = 0;
        setKaydirma(0);
      }).catch((e) => { if (id === istek.current) { setHata(String(e)); setSonuclar([]); setToplam(0); } });
    }, 25);
    return () => window.clearTimeout(z);
  }, [sorguYap, toplamOge, yenile]);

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

  // --- Arama geçmişi ve kayıtlı aramalar ---
  const gecmisEkle = useCallback((m: string) => {
    const a = ayarRef.current;
    const d = m.trim();
    if (d.length < 2 || a.gecmis[0] === d) return;
    kaydet({ ...a, gecmis: [d, ...a.gecmis.filter((x) => x !== d)].slice(0, GECMIS_SINIR) });
  }, [kaydet]);
  useEffect(() => {
    if (metin.trim().length < 2 || toplam === 0) return;
    const z = window.setTimeout(() => gecmisEkle(metin), 1800);
    return () => window.clearTimeout(z);
  }, [metin, toplam, gecmisEkle]);

  const simdiki: Kayitli = { metin, tur, boyut, tarih, kok, harf, sozcuk, yolda, duzenli };
  const ayniKayit = (k: Kayitli) => JSON.stringify(k) === JSON.stringify(simdiki);
  const kayitliVar = ayar.kayitli.some(ayniKayit);
  const kayitDegistir = () => {
    if (kayitliVar) kaydet({ ...ayar, kayitli: ayar.kayitli.filter((k) => !ayniKayit(k)) });
    else if (metin.trim()) kaydet({ ...ayar, kayitli: [simdiki, ...ayar.kayitli].slice(0, KAYIT_SINIR) });
  };
  const kayitUygula = (k: Kayitli) => {
    setMetin(k.metin); setTur(k.tur); setBoyut(k.boyut); setTarih(k.tarih); setKok(k.kok);
    setHarf(k.harf); setSozcuk(k.sozcuk); setYolda(k.yolda); setDuzenli(k.duzenli);
    setAcikGecmis(false); girdi.current?.focus();
  };

  // --- Seçim ve işlemler ---
  const secilenler = (): Sonuc[] => {
    const l = [...secimler].filter((i) => sonuclar[i]).sort((a, b) => a - b).map((i) => sonuclar[i]);
    return l.length ? l : sonuclar[secili] ? [sonuclar[secili]] : [];
  };
  const kaydirGoster = (n: number) => {
    const el = kutu.current;
    if (!el) return;
    if (n * SATIR < el.scrollTop) el.scrollTop = n * SATIR;
    else if ((n + 1) * SATIR > el.scrollTop + el.clientHeight) el.scrollTop = (n + 1) * SATIR - el.clientHeight;
  };
  const sec = (i: number, kip: "tek" | "ctrl" | "shift" = "tek") => {
    const n = Math.max(0, Math.min(sonuclar.length - 1, i));
    if (kip === "ctrl") {
      setSecimler((o) => { const y = new Set(o); if (y.has(n)) y.delete(n); else y.add(n); return y; });
    } else if (kip === "shift") {
      const [a, b] = [Math.min(secili, n), Math.max(secili, n)];
      setSecimler(new Set(Array.from({ length: b - a + 1 }, (_, k) => a + k)));
      setSecili(n); kaydirGoster(n);
      return;
    } else setSecimler(new Set([n]));
    setSecili(n);
    kaydirGoster(n);
  };
  const kopyala = (m: string) => void navigator.clipboard.writeText(m);
  const copeAtIsle = async () => {
    const l = secilenler();
    if (l.length === 0) return;
    if (!window.confirm(`${l.length} ${t(dil, "copeSor")}`)) return;
    await copeAt(l.map((s) => s.yol));
    setYenile((n) => n + 1);
  };
  const aciklari = (l: Sonuc[]) => {
    if (l.length > 5 && !window.confirm(`${l.length} ${t(dil, "menuAc").toLowerCase()}?`)) return;
    l.forEach((s) => void dosyaAc(s.yol));
  };
  const tusa = (e: React.KeyboardEvent) => {
    const girdideMi = e.target === girdi.current;
    if (e.key === "ArrowDown") { e.preventDefault(); sec(secili + 1, e.shiftKey ? "shift" : "tek"); }
    else if (e.key === "ArrowUp") { e.preventDefault(); sec(secili - 1, e.shiftKey ? "shift" : "tek"); }
    else if (e.key === "PageDown") { e.preventDefault(); sec(secili + 12, e.shiftKey ? "shift" : "tek"); }
    else if (e.key === "PageUp") { e.preventDefault(); sec(secili - 12, e.shiftKey ? "shift" : "tek"); }
    else if (e.key === "Enter") {
      if (girdideMi) gecmisEkle(metin);
      const l = secilenler();
      if (l.length === 0) return;
      e.preventDefault();
      if (e.ctrlKey) void klasordeGoster(l[0].yol); else aciklari(l);
    }
    else if (e.key === "a" && e.ctrlKey && !girdideMi) { e.preventDefault(); setSecimler(new Set(sonuclar.map((_, i) => i))); }
    else if (e.key === "c" && e.ctrlKey && (!girdideMi || girdi.current?.selectionStart === girdi.current?.selectionEnd)) {
      const l = secilenler();
      if (l.length) kopyala(l.map((s) => s.yol).join("\n"));
    }
    else if (e.key === "Delete" && !girdideMi) { e.preventDefault(); void copeAtIsle(); }
    else if (e.key === "Escape") {
      if (menu) setMenu(null);
      else if (acikGecmis) setAcikGecmis(false);
      else if (metin) setMetin("");
      else void pencereGizle();
    }
  };

  // --- Sütunlar ---
  const sutunKaydet = (y: Sutunlar) => { setSut(y); kaydet({ ...ayarRef.current, sutunlar: y }); };
  const sutunSurukle = (anahtar: "ad" | "yol" | "boyut" | "tarih") => (e: React.MouseEvent) => {
    e.preventDefault(); e.stopPropagation();
    const x0 = e.clientX, g0 = sutRef.current[anahtar];
    const hareket = (m: MouseEvent) => setSut((o) => ({ ...o, [anahtar]: Math.max(50, Math.round(g0 + m.clientX - x0)) }));
    const birak = () => {
      window.removeEventListener("mousemove", hareket);
      window.removeEventListener("mouseup", birak);
      kaydet({ ...ayarRef.current, sutunlar: sutRef.current });
    };
    window.addEventListener("mousemove", hareket);
    window.addEventListener("mouseup", birak);
  };
  const sutunSigdir = (anahtar: "ad" | "yol" | "boyut" | "tarih") => {
    const c = document.createElement("canvas").getContext("2d");
    if (!c) return;
    c.font = `12px ${getComputedStyle(document.body).fontFamily}`;
    const baslikAd = t(dil, ({ ad: "colAd", yol: "colYol", boyut: "colBoyut", tarih: "colTarih" } as const)[anahtar]);
    let en = c.measureText(baslikAd).width + 18;
    for (const s of sonuclar) {
      const m = anahtar === "ad" ? s.ad : anahtar === "yol" ? s.klasorYolu : anahtar === "boyut" ? (s.klasor ? "" : boyutYaz(s.boyut)) : tarihYaz(s.tarih);
      const w = c.measureText(m).width + (anahtar === "ad" ? 28 : 0);
      if (w > en) en = w;
    }
    sutunKaydet({ ...sut, [anahtar]: Math.max(50, Math.min(1400, Math.ceil(en + 22))) });
  };
  const kolonlar = [`${sut.ad}px`, `${sut.yol}px`, sut.boyutGoster ? `${sut.boyut}px` : "", sut.tarihGoster ? `${sut.tarih}px` : "", "1fr"].filter(Boolean).join(" ");
  const toplamGenislik = 10 + sut.ad + sut.yol + (sut.boyutGoster ? sut.boyut : 0) + (sut.tarihGoster ? sut.tarih : 0) - 20;

  const baslik = (anahtar: "ad" | "yol" | "boyut" | "tarih", ad: Anahtar, sag = false) => (
    <span className="ara-bas-hucre">
      <button type="button" className={`ara-baslik-dugme${sag ? " ara-sag" : ""}`} onClick={() => { if (sirala === anahtar) setAzalan(!azalan); else { setSirala(anahtar); setAzalan(anahtar === "boyut" || anahtar === "tarih"); } }}>
        {t(dil, ad)}{sirala === anahtar ? (azalan ? " ▾" : " ▴") : ""}
      </button>
      <i className="ara-tut" onMouseDown={sutunSurukle(anahtar)} onDoubleClick={() => sutunSigdir(anahtar)} onClick={(e) => e.stopPropagation()} />
    </span>
  );

  const ilk = Math.max(0, Math.floor(kaydirma / SATIR) - 5);
  const son = Math.min(sonuclar.length, Math.ceil((kaydirma + yukseklik) / SATIR) + 5);
  const chip = (acik: boolean, set: (b: boolean) => void, ad: string, ipucu: string, mono = true) => (
    <button type="button" className={`ara-chip${mono ? " mono" : ""}${acik ? " is-acik" : ""}`} title={ipucu} aria-pressed={acik} onClick={() => set(!acik)}>{ad}</button>
  );
  const kokSecenekleri = [{ value: "", label: t(dil, "surucu") }, ...liste.map((s) => ({ value: s.yol, label: `${s.yol}  ${s.ad}`.trim() }))];
  const kayitEtiket = (k: Kayitli) => k.metin + (k.tur !== "hepsi" ? ` · ${t(dil, TURLER.find(([a]) => a === k.tur)?.[1] ?? "tumu")}` : "");
  const gecmisGoster = acikGecmis && !metin && (ayar.gecmis.length > 0 || ayar.kayitli.length > 0);

  return (
    <div className="ara-sayfa" onClick={() => { setMenu(null); setAcikGecmis(false); }} onKeyDown={tusa}>
      <div className="ara-ust">
        <div className="ara-kutu">
          <Search size={18} aria-hidden="true" />
          <input ref={girdi} value={metin} onChange={(e) => setMetin(e.target.value)} onFocus={() => setAcikGecmis(true)} onClick={(e) => { e.stopPropagation(); setAcikGecmis(true); }} placeholder={t(dil, "placeholder")} aria-label={t(dil, "menuAra")} spellCheck={false} autoFocus />
          <span className="ara-sayi">{hata ? "!" : `${toplam.toLocaleString("tr-TR")} ${t(dil, "sonuc")}${ms !== null ? ` · ${ms < 10 ? ms.toFixed(1) : Math.round(ms)} ms` : ""}`}</span>
          <button type="button" className={`ara-yildiz${kayitliVar ? " is-acik" : ""}`} title={kayitliVar ? t(dil, "kaydiKaldir") : t(dil, "aramayiKaydet")} aria-label={t(dil, "aramayiKaydet")} onClick={(e) => { e.stopPropagation(); kayitDegistir(); }}>
            <Star size={16} aria-hidden="true" fill={kayitliVar ? "currentColor" : "none"} />
          </button>
          {gecmisGoster && (
            <div className="ara-gecmis" onClick={(e) => e.stopPropagation()}>
              {ayar.kayitli.length > 0 && <div className="ara-gecmis-baslik">{t(dil, "kayitliAramalar")}</div>}
              {ayar.kayitli.map((k, n) => (
                <div key={`k${n}`} className="ara-gecmis-oge">
                  <button type="button" onClick={() => kayitUygula(k)}><Star size={13} fill="currentColor" aria-hidden="true" /><span>{kayitEtiket(k)}</span></button>
                  <button type="button" className="ara-gecmis-x" aria-label={t(dil, "kaydiKaldir")} title={t(dil, "kaydiKaldir")} onClick={() => kaydet({ ...ayar, kayitli: ayar.kayitli.filter((_, j) => j !== n) })}><X size={13} aria-hidden="true" /></button>
                </div>
              ))}
              {ayar.gecmis.length > 0 && <div className="ara-gecmis-baslik">{t(dil, "sonAramalar")}<button type="button" onClick={() => kaydet({ ...ayar, gecmis: [] })}>{t(dil, "gecmisTemizle")}</button></div>}
              {ayar.gecmis.slice(0, 10).map((g) => (
                <div key={g} className="ara-gecmis-oge">
                  <button type="button" onClick={() => { setMetin(g); setAcikGecmis(false); girdi.current?.focus(); }}><Search size={13} aria-hidden="true" /><span>{g}</span></button>
                </div>
              ))}
            </div>
          )}
        </div>
        <SimgeDugmesi simge={Settings} etiket={t(dil, "menuAyarlar")} onClick={onAyarlar} />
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
      <div className="ara-liste" style={{ ["--kolon" as string]: kolonlar, ["--toplam" as string]: `${toplamGenislik}px` }}>
        <div className="ara-satir ara-bas" onContextMenu={(e) => { e.preventDefault(); setMenu({ x: e.clientX, y: e.clientY, tur: "sutun" }); }}>
          {baslik("ad", "colAd")}{baslik("yol", "colYol")}{sut.boyutGoster && baslik("boyut", "colBoyut", true)}{sut.tarihGoster && baslik("tarih", "colTarih")}
        </div>
        <div className="ara-govde" ref={kutu} tabIndex={-1} onScroll={(e) => setKaydirma(e.currentTarget.scrollTop)}>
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
                      className={`ara-satir${secimler.has(i) ? " is-secili" : ""}`}
                      style={{ position: "absolute", top: i * SATIR, left: 0, right: 0 }}
                      onMouseDown={(e) => {
                        if (e.button !== 0 || e.ctrlKey || e.shiftKey) return;
                        surukle.current = { x: e.clientX, y: e.clientY, i };
                        const hareket = (m: MouseEvent) => {
                          const b = surukle.current;
                          if (!b || Math.hypot(m.clientX - b.x, m.clientY - b.y) < 8) return;
                          surukle.current = null;
                          window.removeEventListener("mousemove", hareket);
                          const yollar = secimler.has(b.i) ? secilenler().map((x) => x.yol) : [sonuclar[b.i].yol];
                          void disaSurukle(yollar);
                        };
                        const birak = () => { surukle.current = null; window.removeEventListener("mousemove", hareket); window.removeEventListener("mouseup", birak); };
                        window.addEventListener("mousemove", hareket);
                        window.addEventListener("mouseup", birak);
                      }}
                      onClick={(e) => { e.stopPropagation(); setMenu(null); setAcikGecmis(false); sec(i, e.ctrlKey ? "ctrl" : e.shiftKey ? "shift" : "tek"); kutu.current?.focus(); }}
                      onDoubleClick={() => void dosyaAc(s.yol)}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        if (!secimler.has(i)) { setSecimler(new Set([i])); setSecili(i); }
                        setMenu({ x: e.clientX, y: e.clientY, tur: "satir" });
                      }}
                    >
                      <span className="ara-ad">{s.klasor ? <Folder size={14} aria-hidden="true" /> : <File size={14} aria-hidden="true" />}<span>{vurgula(s.ad, terimler)}</span></span>
                      <span className="ara-yol" title={s.klasorYolu}>{s.klasorYolu}</span>
                      {sut.boyutGoster && <span className="ara-sag">{s.klasor ? "" : boyutYaz(s.boyut)}</span>}
                      {sut.tarihGoster && <span className="ara-tarih">{tarihYaz(s.tarih)}</span>}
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
          <span>{t(dil, "ipSecim")}</span>
          <span>{t(dil, "ipSil")}</span>
          {secimler.size > 1 && <span className="ara-secsay">{secimler.size} {t(dil, "secildi")}</span>}
        </div>
      </div>
      {menu && menu.tur === "satir" && secilenler().length > 0 && (() => {
        const l = secilenler();
        return (
          <div className="ara-menu" style={{ left: Math.min(menu.x, window.innerWidth - 230), top: Math.min(menu.y, window.innerHeight - 190) }} onClick={(e) => e.stopPropagation()}>
            <button type="button" onClick={() => { aciklari(l); setMenu(null); }}>{t(dil, "menuAc")}</button>
            <button type="button" onClick={() => { void klasordeGoster(l[0].yol); setMenu(null); }}>{t(dil, "menuKlasorde")}</button>
            <button type="button" onClick={() => { kopyala(l.map((s) => s.yol).join("\n")); setMenu(null); }}>{l.length > 1 ? `${t(dil, "yollariKopyala")} (${l.length})` : t(dil, "menuYol")}</button>
            <button type="button" onClick={() => { kopyala(l.map((s) => s.klasorYolu).join("\n")); setMenu(null); }}>{t(dil, "menuKlasorYolu")}</button>
            <button type="button" onClick={() => { setMenu(null); void copeAtIsle(); }}>{t(dil, "copeAt")}{l.length > 1 ? ` (${l.length})` : ""}</button>
          </div>
        );
      })()}
      {menu && menu.tur === "sutun" && (
        <div className="ara-menu" style={{ left: Math.min(menu.x, window.innerWidth - 230), top: Math.min(menu.y, window.innerHeight - 170) }} onClick={(e) => e.stopPropagation()}>
          <label className="ara-menu-onay"><input type="checkbox" checked disabled />{t(dil, "colAd")}</label>
          <label className="ara-menu-onay"><input type="checkbox" checked disabled />{t(dil, "colYol")}</label>
          <label className="ara-menu-onay"><input type="checkbox" checked={sut.boyutGoster} onChange={(e) => sutunKaydet({ ...sut, boyutGoster: e.target.checked })} />{t(dil, "colBoyut")}</label>
          <label className="ara-menu-onay"><input type="checkbox" checked={sut.tarihGoster} onChange={(e) => sutunKaydet({ ...sut, tarihGoster: e.target.checked })} />{t(dil, "colTarih")}</label>
          <button type="button" onClick={() => { sutunKaydet({ ...VARSAYILAN_SUTUN }); setMenu(null); }}>{t(dil, "sutunSifirla")}</button>
        </div>
      )}
    </div>
  );
};
