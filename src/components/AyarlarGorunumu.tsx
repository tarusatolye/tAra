import React, { useEffect, useState } from "react";
import { Info, Monitor, Palette, Search, Settings } from "lucide-react";
import { suruculer, yenidenTara, kisayolAta, kisayolHata, uygBilgi, urlAc } from "../api/tauri";
import { t } from "../i18n";
import type { Ayar, Dil, Surucu, UygBilgi } from "../types/app";
import {
  Anahtar, AyarBolumu, AyarSatiri, Dugme, HakkindaBolumu, Secim, TemaBolumu
} from "./ayarlar";
import { KisayolKutusu } from "./KisayolKutusu";
import { Logo } from "./Logo";

export const REPO = "https://github.com/tarusatolye/tAra";

export const UCUNCU_TARAF = [
  { ad: "Tauri", lisans: "Apache-2.0 / MIT", url: "https://github.com/tauri-apps/tauri" },
  { ad: "React", lisans: "MIT", url: "https://github.com/facebook/react" },
  { ad: "lucide-react", lisans: "ISC", url: "https://github.com/lucide-icons/lucide" },
  { ad: "walkdir (Rust)", lisans: "MIT / Unlicense", url: "https://github.com/BurntSushi/walkdir" },
  { ad: "regex (Rust)", lisans: "MIT / Apache-2.0", url: "https://github.com/rust-lang/regex" },
  { ad: "rayon (Rust)", lisans: "MIT / Apache-2.0", url: "https://github.com/rayon-rs/rayon" },
  { ad: "notify (Rust)", lisans: "CC0-1.0 / Artistic-2.0", url: "https://github.com/notify-rs/notify" },
  { ad: "bincode / serde (Rust)", lisans: "MIT", url: "https://github.com/serde-rs/serde" },
  { ad: "windows-rs (Rust)", lisans: "MIT / Apache-2.0", url: "https://github.com/microsoft/windows-rs" }
];

interface Props { ayar: Ayar; kaydet: (a: Ayar) => void; yenile: () => void }

type Bolum = "genel" | "gorunum" | "indeks" | "arama" | "hakkinda";

const turEtiket = (s: Surucu, dil: Dil) =>
  s.tur === "ag" ? (dil === "en" ? "Network" : "Ağ") : s.tur === "cikarilabilir" ? (dil === "en" ? "Removable" : "Çıkarılabilir") : s.dosya_sistemi || (dil === "en" ? "Fixed" : "Sabit");

export const AyarlarGorunumu: React.FC<Props> = ({ ayar, kaydet, yenile }) => {
  const [bolum, setBolum] = useState<Bolum>("genel");
  const dil = ayar.language;
  const [liste, setListe] = useState<Surucu[]>([]);
  const [bilgi, setBilgi] = useState<UygBilgi | null>(null);
  const [ek, setEk] = useState("");
  const [kisHata, setKisHata] = useState("");
  useEffect(() => { void kisayolHata().then(setKisHata); }, []);
  const [haricMetin, setHaricMetin] = useState(ayar.haric.join("\n"));
  useEffect(() => { void suruculer().then(setListe); void uygBilgi().then(setBilgi); }, [ayar.kokler, ayar.koklerAyarli]);

  const kokDegis = (yol: string, acik: boolean) => {
    // İlk dokunuşta mevcut seçim (varsayılan: sabit sürücüler) açıkça yazılır.
    const temel = ayar.koklerAyarli ? ayar.kokler : liste.filter((s) => s.acik).map((s) => ({ yol: s.yol, acik: true }));
    const digerleri = temel.filter((k) => k.yol.toLowerCase() !== yol.toLowerCase());
    kaydet({ ...ayar, koklerAyarli: true, kokler: [...digerleri, { yol, acik }] });
  };
  const ekKlasorler = ayar.koklerAyarli ? ayar.kokler.filter((k) => !liste.some((s) => s.yol.toLowerCase() === k.yol.toLowerCase())) : [];

  const indeks = {
    icerik: (
      <div className="ayar-iki">
        <AyarBolumu baslik={t(dil, "suruculer")} aciklama={t(dil, "surucuAciklama")}>
          {liste.map((s) => (
            <AyarSatiri key={s.yol} etiket={`${s.yol}  ${s.ad}`.trim()} aciklama={turEtiket(s, dil)}>
              <Anahtar acik={s.acik} onDegis={(v) => kokDegis(s.yol, v)} etiket={s.yol} />
            </AyarSatiri>
          ))}
          {ekKlasorler.map((k) => (
            <AyarSatiri key={k.yol} etiket={k.yol}>
              <Anahtar acik={k.acik} onDegis={(v) => kokDegis(k.yol, v)} etiket={k.yol} />
            </AyarSatiri>
          ))}
          <AyarSatiri etiket={t(dil, "ekKlasor")} aciklama={t(dil, "ekKlasorAciklama")}>
            <div className="ara-ekle">
              <input className="tarus-input" aria-label={t(dil, "ekKlasor")} value={ek} onChange={(e) => setEk(e.target.value)} />
              <Dugme disabled={!ek.trim()} onClick={() => { kokDegis(ek.trim(), true); setEk(""); }}>{t(dil, "ekle")}</Dugme>
            </div>
          </AyarSatiri>
        </AyarBolumu>
        <AyarBolumu>
          <AyarSatiri etiket={t(dil, "haric")} aciklama={t(dil, "haricAciklama")} />
          <div className="ara-haric">
            <textarea
              className="tarus-input" aria-label={t(dil, "haric")} rows={5} spellCheck={false} value={haricMetin}
              onChange={(e) => setHaricMetin(e.target.value)}
              onBlur={() => { const l = haricMetin.split("\n").map((x) => x.trim()).filter(Boolean); if (l.join("\n") !== ayar.haric.join("\n")) kaydet({ ...ayar, haric: l }); }}
            />
          </div>
          <AyarSatiri etiket={t(dil, "gizli")} aciklama={t(dil, "gizliAciklama")}>
            <Anahtar acik={ayar.gizliDahil} onDegis={(v) => kaydet({ ...ayar, gizliDahil: v })} etiket={t(dil, "gizli")} />
          </AyarSatiri>
          <AyarSatiri etiket={t(dil, "yenidenKur")} aciklama={t(dil, "yenidenKurAciklama")}>
            <Dugme onClick={() => void yenidenTara()}>{t(dil, "yenidenKurDugme")}</Dugme>
          </AyarSatiri>
          {bilgi && <AyarSatiri etiket={t(dil, "indeksDosyasi")} deger={`${(bilgi.indeksBoyutu / 1048576).toFixed(0)} MB`} />}
        </AyarBolumu>
      </div>
    )
  };

  const arama = {
    icerik: (
      <AyarBolumu>
        <AyarSatiri etiket={t(dil, "varBuyukKucuk")}>
          <Anahtar acik={ayar.buyukKucukVarsayilan} onDegis={(v) => kaydet({ ...ayar, buyukKucukVarsayilan: v })} etiket={t(dil, "varBuyukKucuk")} />
        </AyarSatiri>
        <AyarSatiri etiket={t(dil, "varYolda")} aciklama={t(dil, "varYoldaAciklama")}>
          <Anahtar acik={ayar.yoldaVarsayilan} onDegis={(v) => kaydet({ ...ayar, yoldaVarsayilan: v })} etiket={t(dil, "varYolda")} />
        </AyarSatiri>
        <AyarSatiri etiket={t(dil, "gecmisAyar")} aciklama={`${ayar.gecmis.length + ayar.kayitli.length} ${t(dil, "gecmisKayit")}`}>
          <Dugme disabled={ayar.gecmis.length + ayar.kayitli.length === 0} onClick={() => kaydet({ ...ayar, gecmis: [], kayitli: [] })}>{t(dil, "temizle")}</Dugme>
        </AyarSatiri>
      </AyarBolumu>
    )
  };

  const genel = (
    <>
      <AyarBolumu baslik={t(dil, "bolUygulama")}>
        <AyarSatiri etiket={t(dil, "dilEtiket")}>
          <Secim deger={dil} onDegis={(v) => kaydet({ ...ayar, language: v === "en" ? "en" : "tr" })} etiket={t(dil, "dilEtiket")} secenekler={[{ value: "tr", label: "Türkçe" }, { value: "en", label: "English" }]} />
        </AyarSatiri>
        <AyarSatiri etiket={t(dil, "girisBaslat")} aciklama={t(dil, "girisBaslatAciklama")}>
          <Anahtar acik={ayar.startAtLogin} onDegis={(v) => kaydet({ ...ayar, startAtLogin: v })} etiket={t(dil, "girisBaslat")} />
        </AyarSatiri>
        <AyarSatiri etiket={t(dil, "kapatinca")} aciklama={t(dil, "kapatincaAciklama")}>
          <Anahtar acik={ayar.kapatincaTepsi} onDegis={(v) => kaydet({ ...ayar, kapatincaTepsi: v })} etiket={t(dil, "kapatinca")} />
        </AyarSatiri>
      </AyarBolumu>
      <AyarBolumu baslik={t(dil, "bolKisayol")}>
        <AyarSatiri etiket={t(dil, "kisayol")} aciklama={t(dil, "kisayolAciklama")}>
          <KisayolKutusu dil={dil} deger={ayar.kisayol} baslangicHata={kisHata} onDegis={async (k) => { await kisayolAta(k); yenile(); }} />
        </AyarSatiri>
      </AyarBolumu>
      <AyarBolumu baslik={t(dil, "gizlilik")}>
        <div className="ayar-metin">{t(dil, "gizlilikMetin")}</div>
        {bilgi && <AyarSatiri etiket={t(dil, "ayarDosyasiEtiket")} deger={<span className="tarus-ayar-mono">{bilgi.ayarDosyasi}</span>} />}
      </AyarBolumu>
    </>
  );

  const bolumler: Array<{ id: Bolum; ad: string; simge: typeof Info; icerik: React.ReactNode }> = [
    { id: "genel", ad: t(dil, "tabGenel"), simge: Settings, icerik: genel },
    { id: "gorunum", ad: t(dil, "tabGorunum"), simge: Palette, icerik: <TemaBolumu dil={dil} tema={ayar.theme} onDegis={(th) => kaydet({ ...ayar, theme: th })} /> },
    { id: "indeks", ad: t(dil, "tabIndeks"), simge: Monitor, icerik: indeks.icerik },
    { id: "arama", ad: t(dil, "tabArama"), simge: Search, icerik: arama.icerik },
    { id: "hakkinda", ad: t(dil, "menuHakkinda"), simge: Info, icerik: (
      <HakkindaBolumu
        dil={dil} uygulama={t(dil, "appTitle")} simge={<Logo />} surum={bilgi?.version ?? __APP_VERSION__}
        aciklama={t(dil, "aboutDesc")} depoUrl={REPO} sozlesmeUrl={`${REPO}/blob/main/KULLANIM-SOZLESMESI.md`}
        ucuncuTaraf={UCUNCU_TARAF} onBaglanti={(u) => void urlAc(u)}
      />
    ) }
  ];
  const aktif = bolumler.find((b) => b.id === bolum) ?? bolumler[0];

  return (
    <div className="ayar-duzen">
      <nav className="ayar-nav" role="tablist" aria-label={t(dil, "menuAyarlar")}>
        {bolumler.map((b) => (
          <React.Fragment key={b.id}>
            {b.id === "hakkinda" && <hr />}
            <button type="button" role="tab" aria-selected={b.id === bolum} className={b.id === bolum ? "is-aktif" : ""} onClick={() => setBolum(b.id)}>
              <b.simge size={15} aria-hidden="true" /><span>{b.ad}</span>
            </button>
          </React.Fragment>
        ))}
      </nav>
      <div className="ayar-icerik" role="tabpanel">{aktif.icerik}</div>
    </div>
  );
};
