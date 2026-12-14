//! Ayar dosyası (ayar.toml) okuma, varsayılanlar ve ilk çalıştırmada şifre üretme.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const VARSAYILAN_AYAR_YOLU: &str = "/data/adb/redmi-sunucu/ayar.toml";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Ayar {
    /// Web panelinin dinlediği port.
    pub port: u16,
    /// Panel giriş kullanıcı adı.
    pub kullanici: String,
    /// Panel giriş şifresi. Boşsa ilk çalıştırmada rastgele üretilip dosyaya yazılır.
    pub sifre: String,
    /// Dosya sunucusunun kök klasörü.
    pub dosya_klasoru: PathBuf,
    /// Günlük dosyası (boşsa sadece bellekte tutulur).
    pub gunluk_dosyasi: Option<PathBuf>,
    /// Arayüz dili: "otomatik" (telefonun dili), "tr" ya da "en".
    pub dil: String,
    pub pil: PilAyar,
    pub tailscale: TailscaleAyar,
    pub guncelleme: GuncellemeAyar,
    pub indirme: IndirmeAyar,
    pub kopru: KopruAyar,
    #[serde(rename = "servis")]
    pub servisler: Vec<ServisAyar>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PilAyar {
    /// Pil koruması açık mı.
    pub aktif: bool,
    /// Bu yüzdenin altına inince şarj açılır.
    pub alt_sinir: u8,
    /// Bu yüzdeye ulaşınca şarj kesilir.
    pub ust_sinir: u8,
    /// Pil bu sıcaklığı (°C) geçerse şarj kesilir.
    pub max_sicaklik: f32,
    /// Kontrol aralığı (saniye).
    pub aralik_sn: u64,
    /// Elle seçilmiş şarj kontrol dosyası. Boşsa otomatik bulunur.
    pub kontrol_dosyasi: Option<String>,
    /// Boşta kipi: üst sınırda şarj girişini kesmek yerine pilin en yüksek gerilimini o anki
    /// gerilime indirir; telefon şarj aletinden beslenir, pil ne dolar ne boşalır.
    /// Dosya yoksa ya da işe yaramazsa eski yönteme (girişi kesme) dönülür.
    pub bosta_kipi: bool,
    /// sysfs kökü (test için değiştirilebilir).
    pub sysfs_kok: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TailscaleAyar {
    /// Uzaktan erişim (Tailscale) açık mı.
    pub aktif: bool,
    /// true: TUN arayüzü dene (telefonun yönlendirmesine dokunur). false: userspace (güvenli varsayılan).
    pub tun: bool,
    /// Tailscale'de görünecek cihaz adı.
    pub makine_adi: String,
    /// Giriş bilgisi ve durum dosyaları.
    pub durum_klasoru: PathBuf,
    /// tailscaled/tailscale programlarının klasörü. Boşsa bu programın klasörü.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program_klasoru: Option<PathBuf>,
}

impl Default for TailscaleAyar {
    fn default() -> Self {
        TailscaleAyar {
            aktif: true,
            tun: false,
            makine_adi: "redmi-sunucu".into(),
            durum_klasoru: PathBuf::from("/data/adb/redmi-sunucu/tailscale"),
            program_klasoru: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct IndirmeAyar {
    /// İndir sekmesi (aria2) açık mı.
    pub aktif: bool,
    /// İndirilenlerin klasörü. Boşsa dosya_klasoru/İndirilenler.
    #[serde(skip_serializing_if = "crate::ayar::yol_bos")]
    pub klasor: PathBuf,
    /// Aynı anda en çok kaç indirme (diğerleri sırada bekler).
    pub ayni_anda: u8,
    /// Boş alan bu yüzdenin altına düşerse indirmeler duraklatılır.
    pub min_bos_yuzde: u8,
    /// Torrent bitince kaç dakika paylaşmaya (seed) devam edilsin. 0 = hemen durdur.
    pub paylasim_dakika: u32,
    /// Toplam indirme hızı sınırı (KB/sn). 0 = sınırsız.
    pub hiz_siniri_kb: u32,
    /// aria2'nin kullanacağı DNS sunucuları (Android'de sistem DNS'i okunamıyor).
    pub dns_sunuculari: Vec<String>,
    /// aria2 kontrol portu (sadece telefonun içinden erişilir).
    pub rpc_portu: u16,
    /// Oturum, günlük, sertifika dosyaları.
    pub durum_klasoru: PathBuf,
    /// aria2c programının klasörü. Boşsa bu programın klasörü.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program_klasoru: Option<PathBuf>,
}

pub fn yol_bos(p: &Path) -> bool {
    p.as_os_str().is_empty()
}

impl Default for IndirmeAyar {
    fn default() -> Self {
        IndirmeAyar {
            aktif: true,
            klasor: PathBuf::new(),
            ayni_anda: 2,
            min_bos_yuzde: 5,
            paylasim_dakika: 0,
            hiz_siniri_kb: 0,
            dns_sunuculari: vec!["1.1.1.1".into(), "8.8.8.8".into()],
            rpc_portu: 6801,
            durum_klasoru: PathBuf::from("/data/adb/redmi-sunucu/indirme"),
            program_klasoru: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GuncellemeAyar {
    /// Açılışta ve 12 saatte bir yeni sürüm var mı bak (kurmaz, sadece haber verir).
    pub otomatik_kontrol: bool,
    /// GitHub deposu (sahip/ad).
    pub depo: String,
    /// GitHub API adresi (test için değiştirilebilir).
    pub api_adresi: String,
    /// Magisk komutu.
    pub magisk: String,
    /// Yeniden başlatma komutu ve argümanları.
    pub yeniden_baslat: Vec<String>,
    /// İndirilen zip'in geçici yeri.
    pub gecici_klasor: PathBuf,
    /// Sadece test için: kurulu sürümü farklı göster.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mevcut_surum: Option<String>,
}

impl Default for GuncellemeAyar {
    fn default() -> Self {
        GuncellemeAyar {
            otomatik_kontrol: true,
            depo: "bengutamga/redmi-sunucu".into(),
            api_adresi: "https://api.github.com".into(),
            magisk: "magisk".into(),
            yeniden_baslat: vec!["svc".into(), "power".into(), "reboot".into()],
            gecici_klasor: PathBuf::from("/data/local/tmp"),
            mevcut_surum: None,
        }
    }
}

/// Fotoğraf köprüsünün sabit yolları. Açma/kapama ve silme süresi panelden değişir
/// (veri klasöründeki kopru/ayar.json).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct KopruAyar {
    /// Gelen fotoğrafların kök klasörü. DCIM altında olmalı: Google Fotoğraflar DCIM'i
    /// "film rulosu" sayıp varsayılan olarak yedekler.
    pub hedef: PathBuf,
    /// Google Fotoğraflar veritabanı klasörü (yüklenen dosyaları öğrenmek için okunur).
    pub gphotos_klasoru: PathBuf,
    /// sqlite3 programı.
    pub sqlite: String,
    /// Medya kütüphanesini tarama komutu (yeni dosyalar Google Fotoğraflar'a görünsün).
    pub tarama_komutu: Vec<String>,
    /// Syncthing yönetim portu (sadece telefonun içinden).
    pub gui_portu: u16,
    /// Yerel DNS aktarıcısının adresleri (Syncthing alan adı çözebilsin).
    pub dns_adresleri: Vec<String>,
    /// syncthing programının klasörü. Boşsa bu programın klasörü.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program_klasoru: Option<PathBuf>,
}

impl Default for KopruAyar {
    fn default() -> Self {
        KopruAyar {
            hedef: PathBuf::from("/storage/emulated/0/DCIM/Kopru"),
            gphotos_klasoru: PathBuf::from("/data/data/com.google.android.apps.photos/databases"),
            sqlite: "/system/bin/sqlite3".into(),
            tarama_komutu: [
                "content", "call", "--uri", "content://media/external_primary/file", "--method", "scan_volume", "--arg",
                "external_primary",
            ]
            .map(String::from)
            .to_vec(),
            gui_portu: 8384,
            dns_adresleri: vec!["127.0.0.1:53".into(), "[::1]:53".into()],
            program_klasoru: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ServisAyar {
    pub ad: String,
    pub komut: String,
    pub argumanlar: Vec<String>,
    pub calisma_klasoru: Option<PathBuf>,
    pub aktif: bool,
}

impl Default for Ayar {
    fn default() -> Self {
        Ayar {
            port: 8080,
            kullanici: "admin".into(),
            sifre: String::new(),
            dosya_klasoru: PathBuf::from("/sdcard/Sunucu"),
            gunluk_dosyasi: Some(PathBuf::from("/data/adb/redmi-sunucu/gunluk.txt")),
            dil: "otomatik".into(),
            pil: PilAyar::default(),
            tailscale: TailscaleAyar::default(),
            guncelleme: GuncellemeAyar::default(),
            indirme: IndirmeAyar::default(),
            kopru: KopruAyar::default(),
            servisler: Vec::new(),
        }
    }
}

impl Default for PilAyar {
    fn default() -> Self {
        PilAyar {
            aktif: true,
            alt_sinir: 40,
            ust_sinir: 80,
            max_sicaklik: 45.0,
            aralik_sn: 30,
            kontrol_dosyasi: None,
            bosta_kipi: true,
            sysfs_kok: PathBuf::from("/sys/class/power_supply"),
        }
    }
}

impl Ayar {
    /// Ayar dosyasını okur. Dosya yoksa varsayılan ayarlarla oluşturur.
    /// Şifre boşsa rastgele şifre üretip dosyaya geri yazar.
    pub fn yukle(yol: &Path) -> Result<(Ayar, bool), String> {
        let mut ayar = if yol.exists() {
            let metin = std::fs::read_to_string(yol)
                .map_err(|e| format!("Ayar dosyası okunamadı ({}): {e}", yol.display()))?;
            toml::from_str::<Ayar>(&metin)
                .map_err(|e| format!("Ayar dosyası hatalı ({}): {e}", yol.display()))?
        } else {
            Ayar::default()
        };
        // GitHub kullanıcı adı değişti (2026-12): eski ad dosyada kaldıysa yenisini kullan.
        if ayar.guncelleme.depo.eq_ignore_ascii_case("avsessisozx/redmi-sunucu") {
            ayar.guncelleme.depo = GuncellemeAyar::default().depo;
        }
        ayar.dogrula()?;
        let mut sifre_uretildi = false;
        if ayar.sifre.trim().is_empty() || !yol.exists() {
            if ayar.sifre.trim().is_empty() {
                ayar.sifre = rastgele_sifre(12);
                sifre_uretildi = true;
            }
            ayar.kaydet(yol)?;
        }
        // Kaydettikten sonra çözülür ki dosyaya sabit yol yazılmasın.
        if yol_bos(&ayar.indirme.klasor) {
            ayar.indirme.klasor = ayar.dosya_klasoru.join("İndirilenler");
        }
        Ok((ayar, sifre_uretildi))
    }

    pub fn kaydet(&self, yol: &Path) -> Result<(), String> {
        if let Some(ust) = yol.parent() {
            std::fs::create_dir_all(ust)
                .map_err(|e| format!("Ayar klasörü oluşturulamadı: {e}"))?;
        }
        let metin = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let gecici = yol.with_extension("toml.yeni");
        std::fs::write(&gecici, metin).map_err(|e| format!("Ayar yazılamadı: {e}"))?;
        std::fs::rename(&gecici, yol).map_err(|e| format!("Ayar yazılamadı: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(yol, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn dogrula(&self) -> Result<(), String> {
        if self.port == 0 {
            return Err("port 0 olamaz".into());
        }
        if self.kullanici.trim().is_empty() {
            return Err("kullanici boş olamaz".into());
        }
        let p = &self.pil;
        if p.alt_sinir >= p.ust_sinir || p.ust_sinir > 100 || p.alt_sinir < 5 {
            return Err(format!(
                "pil sınırları hatalı: alt_sinir ({}) üst_sinir'dan ({}) küçük olmalı, alt en az 5, üst en fazla 100",
                p.alt_sinir, p.ust_sinir
            ));
        }
        if p.aralik_sn == 0 {
            return Err("pil.aralik_sn 0 olamaz".into());
        }
        let i = &self.indirme;
        if i.ayni_anda == 0 || i.min_bos_yuzde > 50 || i.rpc_portu == 0 || i.rpc_portu == self.port {
            return Err("indirme ayarı hatalı: ayni_anda en az 1, min_bos_yuzde en çok 50, rpc_portu panel portundan farklı olmalı".into());
        }
        let g = &self.guncelleme;
        if g.depo.split('/').count() != 2 || g.depo.contains(char::is_whitespace) || g.yeniden_baslat.is_empty() {
            return Err("guncelleme.depo 'sahip/ad' biçiminde, yeniden_baslat boş olmamalı".into());
        }
        let m = &self.tailscale.makine_adi;
        if m.is_empty() || m.len() > 63 || !m.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err("tailscale.makine_adi sadece harf, rakam ve - içermeli (en çok 63)".into());
        }
        for s in &self.servisler {
            if s.ad.trim().is_empty() || s.komut.trim().is_empty() {
                return Err("her [[servis]] için ad ve komut dolu olmalı".into());
            }
        }
        Ok(())
    }
}

pub fn rastgele_sifre(uzunluk: usize) -> String {
    use rand::Rng;
    // Karışması kolay karakterler (0/O, 1/l/I) çıkarıldı.
    const HARFLER: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut r = rand::thread_rng();
    (0..uzunluk)
        .map(|_| HARFLER[r.gen_range(0..HARFLER.len())] as char)
        .collect()
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn dosya_yoksa_olusturur_ve_sifre_uretir() {
        let d = tempfile::tempdir().unwrap();
        let yol = d.path().join("alt/ayar.toml");
        let (a, uretildi) = Ayar::yukle(&yol).unwrap();
        assert!(uretildi);
        assert_eq!(a.sifre.len(), 12);
        assert!(yol.exists());
        // İkinci yüklemede aynı şifre kalmalı.
        let (b, uretildi2) = Ayar::yukle(&yol).unwrap();
        assert!(!uretildi2);
        assert_eq!(a.sifre, b.sifre);
    }

    #[test]
    fn eksik_alanlar_varsayilan_olur() {
        let d = tempfile::tempdir().unwrap();
        let yol = d.path().join("ayar.toml");
        std::fs::write(&yol, "port = 9000\nsifre = \"abc\"\n[pil]\nust_sinir = 70\n").unwrap();
        let (a, _) = Ayar::yukle(&yol).unwrap();
        assert_eq!(a.port, 9000);
        assert_eq!(a.sifre, "abc");
        assert_eq!(a.pil.ust_sinir, 70);
        assert_eq!(a.pil.alt_sinir, 40);
        assert_eq!(a.kullanici, "admin");
    }

    #[test]
    fn hatali_pil_sinirini_reddeder() {
        let d = tempfile::tempdir().unwrap();
        let yol = d.path().join("ayar.toml");
        std::fs::write(&yol, "sifre = \"x\"\n[pil]\nalt_sinir = 90\nust_sinir = 80\n").unwrap();
        assert!(Ayar::yukle(&yol).is_err());
    }

    #[test]
    fn servis_okunur() {
        let d = tempfile::tempdir().unwrap();
        let yol = d.path().join("ayar.toml");
        std::fs::write(
            &yol,
            "sifre = \"x\"\n[[servis]]\nad = \"deneme\"\nkomut = \"/bin/sleep\"\nargumanlar = [\"5\"]\naktif = true\n",
        )
        .unwrap();
        let (a, _) = Ayar::yukle(&yol).unwrap();
        assert_eq!(a.servisler.len(), 1);
        assert_eq!(a.servisler[0].argumanlar, vec!["5"]);
    }
}
