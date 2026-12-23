//! tAra çekirdeği: arayüzden bağımsız indeks, tarama, arama ve izleme.
pub mod indeks;
pub mod izle;
pub mod kanal;
pub mod katla;
#[cfg(windows)]
pub mod mft;
pub mod sorgu;
pub mod tarama;

pub use indeks::{Haric, Indeks};
pub use sorgu::{Sonuc, Sorgu, SorguCevabi};
