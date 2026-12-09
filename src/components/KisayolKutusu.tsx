import React, { useEffect, useState } from "react";
import { Keyboard, X } from "lucide-react";
import { Dugme, SimgeDugmesi } from "./ayarlar";
import { t } from "../i18n";
import type { Dil } from "../types/app";

const DEGISTIRICILER = ["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "AltLeft", "AltRight", "MetaLeft", "MetaRight"];

const GOSTERIM: Record<string, string> = {
  Control: "Ctrl", Shift: "Shift", Alt: "Alt", Super: "⌘", Command: "⌘", CommandOrControl: "Ctrl",
  Space: "Boşluk", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→"
};

export function kisayolGoster(k: string): string[] {
  if (!k) return [];
  return k.split("+").map((p) => GOSTERIM[p] ?? p.replace(/^Digit/, "").replace(/^Key/, ""));
}

function olaydanKisayol(e: KeyboardEvent): string | null {
  if (DEGISTIRICILER.includes(e.code)) return null;
  const parcalar: string[] = [];
  if (e.ctrlKey) parcalar.push("Control");
  if (e.altKey) parcalar.push("Alt");
  if (e.shiftKey) parcalar.push("Shift");
  if (e.metaKey) parcalar.push("Super");
  const yalnizTus = /^(F\d{1,2}|PrintScreen|Pause|ScrollLock)$/.test(e.code);
  if (parcalar.length === 0 && !yalnizTus) return null;
  parcalar.push(e.code.replace(/^Key/, "").replace(/^Digit/, ""));
  return parcalar.join("+");
}

interface Props { dil: Dil; deger: string; onDegis: (k: string) => Promise<void>; baslangicHata?: string }

export const KisayolKutusu: React.FC<Props> = ({ dil, deger, onDegis, baslangicHata = "" }) => {
  const [dinle, setDinle] = useState(false);
  const [hata, setHata] = useState("");
  const [ilkHata, setIlkHata] = useState(baslangicHata);
  useEffect(() => setIlkHata(baslangicHata), [baslangicHata]);

  useEffect(() => {
    if (!dinle) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") { setDinle(false); return; }
      const k = olaydanKisayol(e);
      if (!k) return;
      setDinle(false);
      setHata(""); setIlkHata("");
      void onDegis(k).catch((err) => setHata(String(err)));
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [dinle, onDegis]);

  return (
    <div className="ara-kisayol">
      <div className="ara-kisayol-satir">
        <span className="ara-tuslar">
          {dinle ? <em>{t(dil, "kisDinle")}</em>
            : deger ? kisayolGoster(deger).map((p, i) => <kbd key={i}>{p}</kbd>)
            : <em>{t(dil, "kisKapali")}</em>}
        </span>
        <Dugme simge={Keyboard} onClick={() => { setHata(""); setDinle((d) => !d); }}>{t(dil, "kisDegistir")}</Dugme>
        {deger && (
          <SimgeDugmesi
            simge={X} etiket={t(dil, "kisTemizle")}
            onClick={() => { setHata(""); setDinle(false); void onDegis("").catch((err) => setHata(String(err))); }}
          />
        )}
      </div>
      {(hata || ilkHata) && <p className="ara-hata">{hata ? hata : `${t(dil, "kisKayitsiz")} ${ilkHata}`}</p>}
    </div>
  );
};
