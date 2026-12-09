import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openPath, openUrl as acUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import type { Ayar, Durum, Sorgu, SorguCevabi, Surucu, UygBilgi } from "../types/app";

export const tauriMi = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

// Tarayıcıda (npm run dev) arayüzü denemek için sahte veri.
const SAHTE_AYAR: Ayar = {
  language: "tr", theme: "system", startAtLogin: false, kapatincaTepsi: true, kisayol: "Alt+F", koklerAyarli: false,
  kokler: [], haric: ["node_modules", ".git", "target"], gizliDahil: false, buyukKucukVarsayilan: false, yoldaVarsayilan: true
};
const SAHTE_SURUCULER: Surucu[] = [
  { yol: "C:\\", ad: "Sistem", tur: "sabit", dosya_sistemi: "NTFS", acik: true },
  { yol: "D:\\", ad: "Veri", tur: "sabit", dosya_sistemi: "NTFS", acik: true },
  { yol: "T:\\", ad: "Ağ sürücüsü", tur: "ag", dosya_sistemi: "", acik: false }
];
let sahteAyar = { ...SAHTE_AYAR };
const SAHTE_ADLAR = ["rapor-2026-kasim.pdf", "plan.dwg", "Haftalık rapor_47.pdf", "Keşif raporu.pdf", "notlar.txt", "Kadıköy", "logo.png", "sunum.pptx"];
const sahteSonuc = (i: number) => {
  const ad = SAHTE_ADLAR[i % SAHTE_ADLAR.length] + (i >= SAHTE_ADLAR.length ? ` (${Math.floor(i / SAHTE_ADLAR.length)})` : "");
  return { ad, yol: `D:\\Projeler\\Kadıköy\\${ad}`, klasorYolu: "D:\\Projeler\\Kadıköy", boyut: (i * 7919) % 9_000_000, tarih: 1_764_000_000 - i * 86_400, klasor: ad === "Kadıköy" };
};

export const getAyar = (): Promise<Ayar> => (tauriMi() ? invoke("get_ayar") : Promise.resolve(sahteAyar));
export const setAyar = (ayar: Ayar): Promise<Ayar> => {
  if (!tauriMi()) { sahteAyar = ayar; return Promise.resolve(ayar); }
  return invoke("set_ayar", { ayar });
};
export const kisayolAta = (kisayol: string): Promise<Ayar> => invoke("kisayol_ata", { kisayol });
export const kisayolHata = (): Promise<string> => (tauriMi() ? invoke("kisayol_hata") : Promise.resolve(""));
export const suruculer = (): Promise<Surucu[]> => (tauriMi() ? invoke("suruculer_listesi") : Promise.resolve(SAHTE_SURUCULER));
export const ara = (sorgu: Sorgu): Promise<SorguCevabi> =>
  tauriMi()
    ? invoke("ara", { sorgu })
    : Promise.resolve({ toplam: 128, sonuclar: Array.from({ length: Math.min(sorgu.sinir, 128 - sorgu.atla) }, (_, i) => sahteSonuc(sorgu.atla + i)) });
export const durumOku = (): Promise<Durum> => (tauriMi() ? invoke("durum") : Promise.resolve({ taraniyor: false, sayi: 0, toplam: 1_927_021 }));
export const yenidenTara = (): Promise<void> => (tauriMi() ? invoke("yeniden_tara") : Promise.resolve());
export const uygBilgi = (): Promise<UygBilgi> =>
  tauriMi() ? invoke("uyg_bilgi") : Promise.resolve({ version: __APP_VERSION__, platform: "browser", ayarDosyasi: "(önizleme)", indeksBoyutu: 38_000_000 });

export async function olay<T>(ad: string, f: (v: T) => void): Promise<UnlistenFn> {
  if (!tauriMi()) return () => undefined;
  return listen<T>(ad, (e) => f(e.payload));
}

export const dosyaAc = (yol: string) => (tauriMi() ? openPath(yol) : Promise.resolve());
export const klasordeGoster = (yol: string) => (tauriMi() ? revealItemInDir(yol) : Promise.resolve());
export const urlAc = (url: string) => (tauriMi() ? acUrl(url) : Promise.resolve(void window.open(url, "_blank")));
