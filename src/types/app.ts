export type Dil = "tr" | "en";

export interface KokAyar { yol: string; acik: boolean }

export interface Ayar {
  language: Dil;
  theme: string;
  startAtLogin: boolean;
  girisIlk?: boolean;
  kapatincaTepsi: boolean;
  kisayol: string;
  koklerAyarli: boolean;
  kokler: KokAyar[];
  haric: string[];
  gizliDahil: boolean;
  buyukKucukVarsayilan: boolean;
  yoldaVarsayilan: boolean;
  sutunlar?: Sutunlar | null;
  gecmis: string[];
  kayitli: Kayitli[];
}

export interface Sutunlar { ad: number; yol: number; boyut: number; tarih: number; boyutGoster: boolean; tarihGoster: boolean }

export interface Kayitli {
  metin: string; tur: string; boyut: string; tarih: string; kok: string;
  harf: boolean; sozcuk: boolean; yolda: boolean; duzenli: boolean;
}

export interface Surucu {
  yol: string;
  ad: string;
  tur: "sabit" | "cikarilabilir" | "ag" | "diger";
  dosya_sistemi: string;
  acik: boolean;
}

export interface Sorgu {
  metin: string;
  buyukKucuk: boolean;
  tamSozcuk: boolean;
  duzenli: boolean;
  yolda: boolean;
  tur: string;
  enAz?: number;
  enCok?: number;
  tarihBas?: number;
  tarihBit?: number;
  kok?: string;
  sirala: string;
  azalan: boolean;
  atla: number;
  sinir: number;
}

export interface Sonuc {
  ad: string;
  yol: string;
  klasorYolu: string;
  boyut: number;
  tarih: number;
  klasor: boolean;
}

export interface SorguCevabi { toplam: number; sonuclar: Sonuc[] }

export interface Durum { taraniyor: boolean; sayi: number; toplam: number }

export interface UygBilgi { version: string; platform: string; ayarDosyasi: string; indeksBoyutu: number }
