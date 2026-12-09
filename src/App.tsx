import React, { useEffect, useState } from "react";
import { ArrowLeft } from "lucide-react";
import { getAyar, olay, durumOku, setAyar, urlAc, pencereTemasi } from "./api/tauri";
import { t } from "./i18n";
import type { Ayar, Durum } from "./types/app";
import { AraSayfasi } from "./components/AraSayfasi";
import { AyarlarGorunumu } from "./components/AyarlarGorunumu";
import { Logo } from "./components/Logo";
import { UygulamaKabugu, YAN_AYARLAR, YAN_HAKKINDA, SimgeDugmesi } from "./components/ayarlar";

const TEMALAR = ["karanlik", "modern", "sage", "ocean", "forest", "sunset", "violet", "sand"];
const coz = (th: string): string =>
  th === "system" ? (window.matchMedia?.("(prefers-color-scheme: light)").matches ? "modern" : "karanlik") : TEMALAR.includes(th) ? th : "karanlik";

export const App: React.FC = () => {
  const [ayar, setAyarDurum] = useState<Ayar | null>(null);
  const [sayfa, setSayfa] = useState<string>("ara");
  const [durum, setDurum] = useState<Durum>({ taraniyor: false, sayi: 0, toplam: 0 });
  const [odak, setOdak] = useState(0);

  const yenile = () => void getAyar().then(setAyarDurum);
  const kaydet = (a: Ayar) => { setAyarDurum(a); void setAyar(a).then(setAyarDurum); };

  useEffect(() => {
    yenile();
    void durumOku().then(setDurum);
    const u1 = olay<Durum>("durum", setDurum);
    const u2 = olay<void>("odak-ara", () => { setSayfa("ara"); setOdak((n) => n + 1); });
    return () => { void u1.then((f) => f()); void u2.then((f) => f()); };
  }, []);

  useEffect(() => {
    if (!ayar) return;
    const uygula = () => {
      const kok = document.documentElement;
      TEMALAR.forEach((c) => kok.classList.remove(`theme-${c}`));
      kok.classList.add(`theme-${coz(ayar.theme)}`);
      requestAnimationFrame(() => void pencereTemasi());
    };
    uygula();
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    mq.addEventListener("change", uygula);
    return () => mq.removeEventListener("change", uygula);
  }, [ayar?.theme]);

  useEffect(() => { document.documentElement.lang = ayar?.language ?? "tr"; }, [ayar?.language]);

  if (!ayar) return null;
  const dil = ayar.language;
  const toplamYaz = durum.toplam.toLocaleString("tr-TR");
  const durumMetin = durum.taraniyor
    ? `${t(dil, "indeksleniyor")}… ${durum.sayi.toLocaleString("tr-TR")}`
    : `${toplamYaz} ${t(dil, "ogeIndekslendi")} · ${t(dil, "guncel")}`;

  return (
    <UygulamaKabugu
      uygulama={t(dil, "appTitle")}
      simge={<Logo />}
      surum={__APP_VERSION__}
      onBaglanti={(u) => void urlAc(u)}
      durum={<span>{durumMetin}</span>}
    >
      {sayfa === "ara" && <AraSayfasi ayar={ayar} odak={odak} onAyarlar={() => setSayfa(YAN_AYARLAR)} onHakkinda={() => setSayfa(YAN_HAKKINDA)} kaydet={kaydet} indeksleniyor={durum.taraniyor} toplamOge={durum.taraniyor ? 0 : durum.toplam} />}
      {sayfa !== "ara" && (
        <div className="ara-geri"><SimgeDugmesi simge={ArrowLeft} etiket={t(dil, "geri")} onClick={() => setSayfa("ara")} /><span>{t(dil, sayfa === YAN_AYARLAR ? "menuAyarlar" : "menuHakkinda")}</span></div>
      )}
      {sayfa === YAN_AYARLAR && <AyarlarGorunumu ayar={ayar} kaydet={kaydet} yenile={yenile} sayfa="ayarlar" />}
      {sayfa === YAN_HAKKINDA && <AyarlarGorunumu ayar={ayar} kaydet={kaydet} yenile={yenile} sayfa="hakkinda" />}
    </UygulamaKabugu>
  );
};
