//! Basit günlük: son satırları bellekte tutar, stderr'e ve (varsa) dosyaya yazar.
//! Dosya 1 MB'ı geçince .eski uzantısıyla bir kez yedeklenir.

use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const BELLEK_SATIR: usize = 500;
const MAX_DOSYA: u64 = 1024 * 1024;

struct Gunluk {
    satirlar: VecDeque<String>,
    dosya: Option<PathBuf>,
}

static GUNLUK: OnceLock<Mutex<Gunluk>> = OnceLock::new();

fn al() -> &'static Mutex<Gunluk> {
    GUNLUK.get_or_init(|| {
        Mutex::new(Gunluk {
            satirlar: VecDeque::with_capacity(BELLEK_SATIR),
            dosya: None,
        })
    })
}

pub fn dosya_ayarla(yol: Option<PathBuf>) {
    if let Some(y) = &yol {
        if let Some(ust) = y.parent() {
            let _ = std::fs::create_dir_all(ust);
        }
    }
    al().lock().unwrap_or_else(|e| e.into_inner()).dosya = yol;
}

pub fn zaman_damgasi() -> String {
    // Yerel saat dilimi kütüphanesi kullanmamak için UTC+3 (Türkiye) sabit.
    let sn = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 3 * 3600;
    let gun = sn.div_euclid(86400);
    let g = sn.rem_euclid(86400);
    let (y, a, d) = gunden_tarihe(gun);
    format!(
        "{y:04}-{a:02}-{d:02} {:02}:{:02}:{:02}",
        g / 3600,
        (g % 3600) / 60,
        g % 60
    )
}

// Howard Hinnant'ın civil_from_days algoritması.
pub(crate) fn gunden_tarihe(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn yaz(seviye: &str, mesaj: &str) {
    let satir = format!("{} [{}] {}", zaman_damgasi(), seviye, mesaj);
    eprintln!("{satir}");
    let mut g = al().lock().unwrap_or_else(|e| e.into_inner());
    if g.satirlar.len() >= BELLEK_SATIR {
        g.satirlar.pop_front();
    }
    g.satirlar.push_back(satir.clone());
    if let Some(yol) = g.dosya.clone() {
        if std::fs::metadata(&yol).map(|m| m.len() > MAX_DOSYA).unwrap_or(false) {
            let _ = std::fs::rename(&yol, yol.with_extension("eski.txt"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&yol) {
            let _ = writeln!(f, "{satir}");
        }
    }
}

pub fn son_satirlar(adet: usize) -> Vec<String> {
    let g = al().lock().unwrap_or_else(|e| e.into_inner());
    let bas = g.satirlar.len().saturating_sub(adet);
    g.satirlar.iter().skip(bas).cloned().collect()
}

#[macro_export]
macro_rules! bilgi {
    ($($t:tt)*) => { $crate::gunluk::yaz("BİLGİ", &format!($($t)*)) };
}
#[macro_export]
macro_rules! uyari {
    ($($t:tt)*) => { $crate::gunluk::yaz("UYARI", &format!($($t)*)) };
}
#[macro_export]
macro_rules! hata {
    ($($t:tt)*) => { $crate::gunluk::yaz("HATA", &format!($($t)*)) };
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn tarih_dogru() {
        assert_eq!(gunden_tarihe(0), (1970, 1, 1));
        // 2026-11-28 = 20785. gün
        assert_eq!(gunden_tarihe(20785), (2026, 11, 28));
        assert_eq!(gunden_tarihe(11016), (2000, 2, 29));
    }
}
