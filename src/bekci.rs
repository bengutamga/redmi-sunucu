//! Bekçi: sunucunun kendi sağlığı.
//! - Dışarıdan bekçi: birkaç dakikada bir bir adrese (ör. Healthchecks.io) istek atar. İstek gelmezse
//!   o site sahibine e-posta yollar; telefon ya da ev interneti düşünce haber böyle gelir.
//! - Wi-Fi ve internet bekçisi: modeme ulaşılamazsa Wi-Fi'yi kapatıp açar, olmazsa (sınırlı) telefonu
//!   yeniden başlatır. İnternet sağlayıcıdan gitmişse hiçbir şey yapmaz, yalnız kaydeder.
//! - Kesinti kaydı: internet, Wi-Fi, elektrik (şarj kablosundan güç gelmemesi) ve telefonun kapalı
//!   kaldığı süreler kaydedilir; internet dönünce Telegram'dan özet gider.
//! - Haftalık bakım: belirlenen gece, iş yoksa yt-dlp güncellenir ve telefon yeniden başlatılır.
//! - Güncellemeyi geri alma: yeni sürüm 2 dakika sağlam çalışınca service.sh'a "tamam" işareti verilir;
//!   işaret gelmezse service.sh eski sürüme döner. Geri dönüldüyse burada haber verilir.

use crate::pil::PaylasilanPil;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Panelden değişen ayarlar.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BekciAyar {
    /// Dışarıdan bekçi adresi (https). Boşsa kapalı.
    pub ping_adresi: String,
    /// Kaç dakikada bir istek atılsın.
    pub ping_dk: u32,
    /// Modeme ulaşılamazsa Wi-Fi'yi kapatıp açsın.
    pub wifi_bekcisi: bool,
    /// Wi-Fi kapatıp açmak işe yaramazsa telefonu yeniden başlatsın (6 saatte en çok bir).
    pub yeniden_baslatabilir: bool,
    /// Haftalık bakım (yt-dlp güncelleme + yeniden başlatma).
    pub haftalik_bakim: bool,
    /// 0 = Pazartesi … 6 = Pazar.
    pub bakim_gunu: u8,
    /// Türkiye saatiyle başlangıç saati (0-23). Bu saatten sonraki 3 saat içinde iş yoksa yapılır.
    pub bakim_saati: u8,
}

impl Default for BekciAyar {
    fn default() -> Self {
        BekciAyar {
            ping_adresi: String::new(),
            ping_dk: 5,
            wifi_bekcisi: true,
            yeniden_baslatabilir: true,
            haftalik_bakim: true,
            bakim_gunu: 6,
            bakim_saati: 4,
        }
    }
}

impl BekciAyar {
    pub fn dogrula(&self) -> Result<(), String> {
        let a = self.ping_adresi.trim();
        if !a.is_empty() && (!a.starts_with("https://") || a.len() > 300 || a.contains(char::is_whitespace)) {
            return Err(t!("Bekçi adresi https:// ile başlamalı (Healthchecks.io'daki 'ping URL').", "The monitor address must start with https:// (the 'ping URL' on Healthchecks.io).").into());
        }
        if !(1..=60).contains(&self.ping_dk) {
            return Err(t!("Bekçi aralığı 1 ile 60 dakika arasında olmalı.", "The monitor interval must be between 1 and 60 minutes.").into());
        }
        if self.bakim_gunu > 6 || self.bakim_saati > 23 {
            return Err(t!("Bakım günü 0-6, saati 0-23 olmalı.", "Maintenance day must be 0-6 and hour 0-23.").into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Kesinti {
    /// internet | wifi | elektrik | kapali
    pub tur: String,
    pub basla: u64,
    pub bitis: Option<u64>,
    #[serde(default)]
    pub not: String,
    #[serde(default)]
    pub bildirildi: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Kayit {
    ayar: BekciAyar,
    kesintiler: Vec<Kesinti>,
    /// Sunucunun en son çalıştığı an (telefon kapalı kaldı mı anlamak için).
    son_gorulme: u64,
    /// Bekçinin ya da bakımın en son yeniden başlattığı an.
    son_yeniden_baslatma: u64,
    son_bakim: u64,
    son_ytdlp: u64,
    /// İnternet gelince gönderilecek mesajlar.
    bekleyen: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct BekciDurum {
    pub internet: Option<bool>,
    pub wifi_ip: Option<bool>,
    pub modem: Option<bool>,
    pub modem_adresi: Option<String>,
    pub son_kontrol: Option<String>,
    pub ping_son: Option<String>,
    pub ping_hata: Option<String>,
    pub wifi_toparlama: u32,
    pub bakim_notu: String,
}

const EN_COK_KESINTI: usize = 200;
const IKI_KAPALI_ESIGI: u64 = 180;

/// Telefon açılışta saati ağdan alana kadar eski bir tarih gösterebilir (ör. 2023); o sırada kayıt tutulmaz.
pub const SAAT_ESIGI: u64 = 1_764_547_200; // 2025-12-01
pub fn saat_gecerli(s: u64) -> bool {
    s >= SAAT_ESIGI
}

/// Telefon (ya da sunucu) kapalı kaldıysa: açık kalmış kesintileri kapanma anında bitir, kapalı süreyi ekle.
fn acilis_hesabi(kayit: &mut Kayit, s: u64) {
    if kayit.son_gorulme > 0 && s > kayit.son_gorulme {
        let son = kayit.son_gorulme;
        for k in kayit.kesintiler.iter_mut().filter(|k| k.bitis.is_none()) {
            k.bitis = Some(son.max(k.basla));
            k.not = t!("(Sonrasında sunucu kapandı.)", "(The server stopped afterwards.)").into();
        }
        let planli = kayit.son_yeniden_baslatma >= son.saturating_sub(600);
        if s - son > IKI_KAPALI_ESIGI && !planli {
            kayit.kesintiler.push(Kesinti { tur: "kapali".into(), basla: son, bitis: Some(s), ..Default::default() });
        }
    }
    kayit.son_gorulme = s;
}

pub fn simdi() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Türkiye saatiyle (UTC+3) haftanın günü (0 = Pazartesi) ve saat.
pub fn gun_saat(t: u64) -> (u8, u8) {
    let yerel = t + 3 * 3600;
    let gun = yerel / 86400;
    // 1970-01-01 Perşembe (3).
    (((gun + 3) % 7) as u8, ((yerel % 86400) / 3600) as u8)
}

/// "14:02" ya da farklı günse "13.12 14:02".
pub fn saat_yaz(t: u64, bugun: u64) -> String {
    let y = t + 3 * 3600;
    let (g, s, d) = (y / 86400, (y % 86400) / 3600, (y % 3600) / 60);
    if g == (bugun + 3 * 3600) / 86400 {
        format!("{s:02}:{d:02}")
    } else {
        let (_, ay, gun) = crate::gunluk::gunden_tarihe(g as i64);
        format!("{gun:02}.{ay:02} {s:02}:{d:02}")
    }
}

pub fn sure_yaz(sn: u64) -> String {
    let dk = sn.div_ceil(60);
    if dk < 60 {
        tf!("{dk} dk", "{dk} min")
    } else {
        let (s, d) = (dk / 60, dk % 60);
        if d == 0 { tf!("{s} sa", "{s} h") } else { tf!("{s} sa {d} dk", "{s} h {d} min") }
    }
}

/// Kapanmış bir kesintinin Telegram mesajı. Kısa internet kesintileri (2 dk altı) bildirilmez.
pub fn kesinti_mesaji(k: &Kesinti, bugun: u64) -> Option<String> {
    let bitis = k.bitis?;
    let sure = bitis.saturating_sub(k.basla);
    let araligi = format!("{}–{}", saat_yaz(k.basla, bugun), saat_yaz(bitis, bugun));
    let ek = if k.not.is_empty() { String::new() } else { format!(" {}", k.not) };
    let m = match k.tur.as_str() {
        "internet" if sure >= 120 => tf!("🌐 İnternet {araligi} arası kesikti ({}). Modeme ulaşılıyordu; kesinti sağlayıcıdan.", "🌐 The internet was down {araligi} ({}). The router was reachable; the outage was on the provider's side.", sure_yaz(sure)),
        "wifi" if sure >= 120 => tf!("📶 Wi-Fi bağlantısı {araligi} arası yoktu ({}).", "📶 Wi-Fi was down {araligi} ({}).", sure_yaz(sure)),
        "elektrik" if sure >= 60 => tf!("⚡ Şarj kablosundan {araligi} arası güç gelmedi ({}). Elektrik kesilmiş ya da şarj aleti/bilgisayar kapanmış olabilir.", "⚡ No power came through the charging cable {araligi} ({}). The power may have been cut, or the charger/computer turned off.", sure_yaz(sure)),
        "kapali" => tf!("📴 Sunucu {araligi} arası çalışmıyordu ({}).", "📴 The server was not running {araligi} ({}).", sure_yaz(sure)),
        _ => return None,
    };
    Some(m + &ek)
}

/// `ip route show table all` çıktısından Wi-Fi'nin modem adresi.
pub fn modem_adresi_coz(cikti: &str, arayuz: &str) -> Option<Ipv4Addr> {
    cikti.lines().find_map(|l| {
        let p: Vec<&str> = l.split_whitespace().collect();
        if p.first() != Some(&"default") {
            return None;
        }
        let via = p.iter().position(|x| *x == "via")?;
        let dev = p.iter().position(|x| *x == "dev")?;
        if p.get(dev + 1) != Some(&arayuz) {
            return None;
        }
        p.get(via + 1)?.parse().ok()
    })
}

/// Bağlanılabiliyor mu: bağlantı kurulursa ya da karşı taraf reddederse (cihaz ayakta) evet.
fn ulasilir(adres: SocketAddr, sn: u64) -> bool {
    match TcpStream::connect_timeout(&adres, Duration::from_secs(sn)) {
        Ok(_) => true,
        Err(e) => e.kind() == std::io::ErrorKind::ConnectionRefused,
    }
}

fn internet_var() -> bool {
    ["1.1.1.1:443", "8.8.8.8:443", "9.9.9.9:443"]
        .iter()
        .filter_map(|a| a.parse().ok())
        .any(|a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).is_ok())
}

/// Wi-Fi'ı açar/kapar. Önce `cmd wifi`, olmazsa `svc wifi`; sonucu günlüğe yazar.
async fn wifi_ac_kapa(ac: bool) {
    let denemeler: [(&str, Vec<&str>); 2] = [
        ("cmd", vec!["wifi", "set-wifi-enabled", if ac { "enabled" } else { "disabled" }]),
        ("svc", vec!["wifi", if ac { "enable" } else { "disable" }]),
    ];
    for (prog, args) in denemeler {
        let cikti = tokio::process::Command::new(prog)
            .args(&args)
            .stdin(std::process::Stdio::null())
            .output();
        match tokio::time::timeout(Duration::from_secs(20), cikti).await {
            Ok(Ok(o)) if o.status.success() => {
                bilgi!("Bekçi: Wi-Fi {} ({prog}).", if ac { "açıldı" } else { "kapatıldı" });
                return;
            }
            Ok(Ok(o)) => uyari!(
                "Bekçi: {prog} {} başarısız ({}): {}{}",
                args.join(" "),
                o.status,
                String::from_utf8_lossy(&o.stdout).trim(),
                String::from_utf8_lossy(&o.stderr).trim()
            ),
            Ok(Err(e)) => uyari!("Bekçi: {prog} çalıştırılamadı: {e}"),
            Err(_) => uyari!("Bekçi: {prog} {} 20 sn'de bitmedi.", args.join(" ")),
        }
    }
}

fn wifi_ipv4() -> Option<Ipv4Addr> {
    crate::baglanti::adresler().into_iter().find_map(|a| {
        if a.arayuz != "wlan0" {
            return None;
        }
        match a.ip.parse::<IpAddr>().ok()? {
            IpAddr::V4(v) => Some(v),
            _ => None,
        }
    })
}

fn modem_bul(wifi: Ipv4Addr) -> Ipv4Addr {
    let cikti = std::process::Command::new("ip")
        .args(["-4", "route", "show", "table", "all"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    modem_adresi_coz(&cikti, "wlan0").unwrap_or_else(|| {
        let o = wifi.octets();
        Ipv4Addr::new(o[0], o[1], o[2], 1)
    })
}

struct AgSonucu {
    internet: bool,
    wifi_ip: bool,
    modem: Option<bool>,
    modem_adresi: Option<Ipv4Addr>,
}

fn ag_kontrol() -> AgSonucu {
    let internet = internet_var();
    let wifi = wifi_ipv4();
    let (modem, modem_adresi) = match wifi {
        Some(w) => {
            let m = modem_bul(w);
            let ulasti = [80u16, 53, 443].iter().any(|p| ulasilir(SocketAddr::new(IpAddr::V4(m), *p), 3));
            (Some(ulasti), Some(m))
        }
        None => (None, None),
    };
    AgSonucu { internet, wifi_ip: wifi.is_some(), modem, modem_adresi }
}

pub fn acik_kalma_sn() -> u64 {
    std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.split('.').next()?.parse().ok())
        .unwrap_or(0)
}

/// Wi-Fi bekçisinin bu adımda ne yapacağı (saf karar, test edilir).
#[derive(Debug, PartialEq)]
pub enum WifiAdim {
    Bekle,
    Toparla,
    YenidenBaslat,
}

pub struct WifiDurumu {
    pub kesinti_sn: u64,
    pub son_toparlamadan_sn: u64,
    pub toparlama: u32,
    pub acik_kalma_sn: u64,
    pub son_yeniden_baslatmadan_sn: u64,
    pub elektrik_var: bool,
}

pub fn wifi_karari(a: &BekciAyar, d: &WifiDurumu) -> WifiAdim {
    if !a.wifi_bekcisi || d.kesinti_sn < 180 {
        return WifiAdim::Bekle;
    }
    if d.toparlama < 3 && d.son_toparlamadan_sn >= 600 {
        return WifiAdim::Toparla;
    }
    if a.yeniden_baslatabilir
        && d.toparlama >= 2
        && d.kesinti_sn >= 1200
        && d.acik_kalma_sn >= 1800
        && d.son_yeniden_baslatmadan_sn >= 6 * 3600
        && d.elektrik_var
    {
        return WifiAdim::YenidenBaslat;
    }
    WifiAdim::Bekle
}

/// Bakım zamanı mı (saf karar).
pub fn bakim_zamani(a: &BekciAyar, simdi: u64, son_bakim: u64, acik_kalma: u64) -> bool {
    if !a.haftalik_bakim || acik_kalma < 12 * 3600 || simdi.saturating_sub(son_bakim) < 5 * 86400 {
        return false;
    }
    let (gun, saat) = gun_saat(simdi);
    gun == a.bakim_gunu && (a.bakim_saati..a.bakim_saati.saturating_add(3)).contains(&saat)
}

#[derive(Clone)]
pub struct Bekci {
    kayit: Arc<Mutex<Kayit>>,
    pub durum: Arc<Mutex<BekciDurum>>,
    dosya: PathBuf,
    veri: PathBuf,
}

fn kilit<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ağır işler sürüyor mu (bakımda yeniden başlatmamak için).
pub struct Isler {
    pub telegram: crate::telegram::Telegram,
    pub video: crate::video::Video,
    pub islemler: crate::islem::Islemler,
    pub indirici: crate::indirme::Indirici,
}

impl Isler {
    pub async fn suren(&self) -> Option<String> {
        if self.telegram.suren_is_var() {
            return Some(t!("Telegram işi sürüyor", "a Telegram job is running").into());
        }
        if self.video.liste().iter().any(|v| matches!(v.durum.as_str(), "sirada" | "aktif" | "isleniyor")) {
            return Some(t!("video indirmesi sürüyor", "a video download is running").into());
        }
        if self.islemler.liste().iter().any(|i| matches!(i.durum.as_str(), "sirada" | "calisiyor")) {
            return Some(t!("dosya işlemi sürüyor", "a file job is running").into());
        }
        if self.indirici.hazir() {
            if let Ok(l) = self.indirici.liste().await {
                if l.iter().any(|g| g.durum == "aktif" && !g.metadata) {
                    return Some(t!("indirme sürüyor", "a download is running").into());
                }
            }
        }
        None
    }
}

impl Bekci {
    pub fn yeni(veri: &Path) -> Self {
        let dosya = veri.join("bekci.json");
        let mut kayit: Kayit = std::fs::read_to_string(&dosya).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let s = simdi();
        // Saat henüz eşitlenmediyse (açılışta 2023 gibi) bu hesap dongu() içinde saat düzelince yapılır.
        if saat_gecerli(s) {
            acilis_hesabi(&mut kayit, s);
        }
        let b = Bekci { kayit: Arc::new(Mutex::new(kayit)), durum: Default::default(), dosya, veri: veri.to_path_buf() };
        // service.sh eski sürüme döndüyse haber ver.
        let geri = veri.join("geri-alindi");
        if let Ok(icerik) = std::fs::read_to_string(&geri) {
            let p: Vec<&str> = icerik.trim().split('|').collect();
            let (yeni, eski) = (p.first().copied().unwrap_or("?"), p.get(1).copied().unwrap_or("?"));
            let m = tf!("⚠️ Güncelleme geri alındı: {yeni} 10 dakika içinde sağlam açılamadı, telefon {eski} sürümüne döndü. Hata raporu panelde (Rapor sekmesi).", "⚠️ Update rolled back: {yeni} did not start properly within 10 minutes, so the phone went back to {eski}. The error report is in the panel (Report tab).");
            uyari!("{m}");
            kilit(&b.kayit).bekleyen.push(m);
            let _ = std::fs::remove_file(&geri);
        }
        b.kaydet();
        b
    }

    fn kaydet(&self) {
        let metin = match serde_json::to_string(&*kilit(&self.kayit)) {
            Ok(m) => m,
            Err(_) => return,
        };
        let gecici = self.dosya.with_extension("json.yeni");
        if std::fs::write(&gecici, metin).is_ok() {
            let _ = std::fs::rename(&gecici, &self.dosya);
        }
    }

    pub fn ayar(&self) -> BekciAyar {
        kilit(&self.kayit).ayar.clone()
    }

    pub fn ayarla(&self, a: BekciAyar) -> Result<(), String> {
        a.dogrula()?;
        let mut a = a;
        a.ping_adresi = a.ping_adresi.trim().to_string();
        kilit(&self.kayit).ayar = a;
        self.kaydet();
        Ok(())
    }

    pub fn panel_bilgisi(&self) -> serde_json::Value {
        let k = kilit(&self.kayit);
        let mut d = kilit(&self.durum).clone();
        if d.bakim_notu.is_empty() && k.ayar.haftalik_bakim {
            d.bakim_notu = if k.son_bakim > 0 {
                tf!("Son bakım: {}", "Last maintenance: {}", saat_yaz(k.son_bakim, 0))
            } else {
                t!("Henüz bakım yapılmadı.", "No maintenance yet.").into()
            };
        }
        let mut kesintiler: Vec<&Kesinti> = k.kesintiler.iter().rev().take(30).collect();
        kesintiler.sort_by_key(|k| std::cmp::Reverse(k.basla));
        serde_json::json!({
            "ayar": k.ayar,
            "durum": d,
            "kesintiler": kesintiler,
            "simdi": simdi(),
        })
    }

    fn kesinti_ac(&self, tur: &str, basla: u64) {
        let mut k = kilit(&self.kayit);
        if k.kesintiler.iter().any(|x| x.tur == tur && x.bitis.is_none()) {
            return;
        }
        k.kesintiler.push(Kesinti { tur: tur.into(), basla, ..Default::default() });
        let fazla = k.kesintiler.len().saturating_sub(EN_COK_KESINTI);
        k.kesintiler.drain(..fazla);
        drop(k);
        bilgi!("Bekçi: kesinti başladı ({tur}).");
        self.kaydet();
    }

    fn kesinti_kapat(&self, turler: &[&str], bitis: u64, not: Option<String>) {
        let mut degisti = false;
        for x in kilit(&self.kayit).kesintiler.iter_mut().filter(|x| x.bitis.is_none() && turler.contains(&x.tur.as_str())) {
            x.bitis = Some(bitis);
            if let Some(n) = &not {
                x.not = n.clone();
            }
            bilgi!("Bekçi: kesinti bitti ({}, {}).", x.tur, sure_yaz(bitis.saturating_sub(x.basla)));
            degisti = true;
        }
        if degisti {
            self.kaydet();
        }
    }

    fn acik_kesinti(&self, tur: &str) -> Option<u64> {
        kilit(&self.kayit).kesintiler.iter().find(|x| x.tur == tur && x.bitis.is_none()).map(|x| x.basla)
    }

    /// Bekleyen mesajları ve bildirilmemiş kesintileri gönderir.
    async fn bildir(&self, telegram: &crate::telegram::Telegram) {
        let s = simdi();
        let (bekleyen, kesintiler): (Vec<String>, Vec<(usize, Option<String>)>) = {
            let k = kilit(&self.kayit);
            (
                k.bekleyen.clone(),
                k.kesintiler.iter().enumerate().filter(|(_, x)| x.bitis.is_some() && !x.bildirildi).map(|(i, x)| (i, kesinti_mesaji(x, s))).collect(),
            )
        };
        let mut gonderilen = 0;
        for m in &bekleyen {
            if !telegram.sahibe_yaz(m).await {
                break;
            }
            gonderilen += 1;
        }
        let mut bildirilen = Vec::new();
        for (i, m) in kesintiler {
            match m {
                Some(m) => {
                    if !telegram.sahibe_yaz(&m).await {
                        break;
                    }
                    bildirilen.push(i);
                }
                None => bildirilen.push(i),
            }
        }
        if gonderilen > 0 || !bildirilen.is_empty() {
            let mut k = kilit(&self.kayit);
            let n = gonderilen.min(k.bekleyen.len());
            k.bekleyen.drain(..n);
            for i in bildirilen {
                if let Some(x) = k.kesintiler.get_mut(i) {
                    x.bildirildi = true;
                }
            }
            drop(k);
            self.kaydet();
        }
    }

    fn yeniden_baslat(&self, komut: &[String], neden: &str) {
        uyari!("Bekçi: telefon yeniden başlatılıyor ({neden}).");
        kilit(&self.kayit).son_yeniden_baslatma = simdi();
        self.kaydet();
        if let Some((p, arg)) = komut.split_first() {
            let _ = std::process::Command::new(p).args(arg).status();
        }
    }

    /// Yeni sürüm 2 dakika sağlam çalıştıysa service.sh'a "tamam" der (yoksa service.sh eski sürüme döner).
    async fn deneme_onayla(&self, port: u16, mut kapat: tokio::sync::watch::Receiver<bool>) {
        let surum = self.veri.join("deneme-surum");
        if !surum.exists() {
            return;
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(120)) => {}
            _ = kapat.changed() => return,
        }
        let saglam = tokio::task::spawn_blocking(move || panel_yanitliyor(port)).await.unwrap_or(false);
        if saglam {
            let _ = std::fs::write(self.veri.join("deneme-tamam"), crate::web::SURUM);
            bilgi!("Güncelleme denemesi: v{} sağlam çalışıyor, onaylandı.", crate::web::SURUM);
        } else {
            uyari!("Güncelleme denemesi: panel yanıt vermiyor; onaylanmadı (service.sh eski sürüme dönebilir).");
        }
    }

    pub async fn dongu(
        self,
        ayar: Arc<crate::ayar::Ayar>,
        pil: PaylasilanPil,
        isler: Isler,
        mut kapat: tokio::sync::watch::Receiver<bool>,
    ) {
        {
            let b = self.clone();
            let k = kapat.clone();
            let port = ayar.port;
            tokio::spawn(async move { b.deneme_onayla(port, k).await });
        }
        let komut = ayar.guncelleme.yeniden_baslat.clone();
        let mut aralik = tokio::time::interval(Duration::from_secs(30));
        let mut tur: u64 = 0;
        let mut saat_hazirdi = saat_gecerli(simdi());
        let mut onceki_kablo: Option<bool> = None;
        let mut kablo_kesildi_an: u64 = 0;
        let mut pil_kesinti_basi: Option<u8> = None;
        let mut son_ping: u64 = 0;
        let mut toparlama: u32 = 0;
        let mut son_toparlama: u64 = 0;
        loop {
            tokio::select! {
                _ = aralik.tick() => {}
                _ = kapat.changed() => break,
            }
            let s = simdi();
            if !saat_gecerli(s) {
                continue;
            }
            if !saat_hazirdi {
                saat_hazirdi = true;
                let mut k = kilit(&self.kayit);
                if k.son_gorulme < SAAT_ESIGI || s.saturating_sub(k.son_gorulme) > 60 {
                    acilis_hesabi(&mut k, s);
                }
            }
            tur += 1;
            let a = self.ayar();

            // Elektrik: kablo iki okuma üst üste aynıysa kabul edilir.
            let (kablo, yuzde) = {
                let p = kilit(&pil);
                (p.kablo, p.yuzde)
            };
            if kablo == Some(false) {
                if onceki_kablo != Some(false) {
                    kablo_kesildi_an = s;
                    pil_kesinti_basi = yuzde;
                } else {
                    self.kesinti_ac("elektrik", kablo_kesildi_an);
                }
            } else if kablo == Some(true) && onceki_kablo == Some(true) && self.acik_kesinti("elektrik").is_some() {
                let not = match (pil_kesinti_basi, yuzde) {
                    (Some(b), Some(y)) if b > y => Some(tf!("Pil %{b} → %{y}.", "Battery {b}% → {y}%.")),
                    _ => None,
                };
                self.kesinti_kapat(&["elektrik"], s, not);
            }
            onceki_kablo = kablo;
            let elektrik_var = self.acik_kesinti("elektrik").is_none();

            // Ağ: dakikada bir.
            if tur % 2 == 1 {
                let r = tokio::task::spawn_blocking(ag_kontrol).await.unwrap_or(AgSonucu { internet: false, wifi_ip: false, modem: None, modem_adresi: None });
                {
                    let mut d = kilit(&self.durum);
                    d.internet = Some(r.internet);
                    d.wifi_ip = Some(r.wifi_ip);
                    d.modem = r.modem;
                    d.modem_adresi = r.modem_adresi.map(|m| m.to_string());
                    d.son_kontrol = Some(crate::gunluk::zaman_damgasi());
                    d.wifi_toparlama = toparlama;
                }
                let wifi_sorunu = !r.wifi_ip || r.modem == Some(false);
                if r.internet || (!wifi_sorunu && r.modem == Some(true)) {
                    self.kesinti_kapat(&["wifi"], s, None);
                }
                if r.internet {
                    self.kesinti_kapat(&["internet"], s, None);
                    toparlama = 0;
                } else if wifi_sorunu {
                    self.kesinti_ac("wifi", s);
                    let basla = self.acik_kesinti("wifi").unwrap_or(s);
                    let karar = wifi_karari(&a, &WifiDurumu {
                        kesinti_sn: s.saturating_sub(basla),
                        son_toparlamadan_sn: s.saturating_sub(son_toparlama),
                        toparlama,
                        acik_kalma_sn: acik_kalma_sn(),
                        son_yeniden_baslatmadan_sn: s.saturating_sub(kilit(&self.kayit).son_yeniden_baslatma),
                        elektrik_var,
                    });
                    match karar {
                        WifiAdim::Toparla => {
                            uyari!("Bekçi: modeme {} dakikadır ulaşılamıyor, Wi-Fi kapatılıp açılıyor.", s.saturating_sub(basla) / 60);
                            wifi_ac_kapa(false).await;
                            tokio::time::sleep(Duration::from_secs(5)).await;
                            wifi_ac_kapa(true).await;
                            toparlama += 1;
                            son_toparlama = simdi();
                        }
                        WifiAdim::YenidenBaslat => {
                            let not = t!("Wi-Fi kapatıp açmak işe yaramadı; telefon yeniden başlatıldı.", "Turning Wi-Fi off and on did not help; the phone was restarted.");
                            for x in kilit(&self.kayit).kesintiler.iter_mut().filter(|x| x.tur == "wifi" && x.bitis.is_none()) {
                                x.not = not.into();
                            }
                            self.yeniden_baslat(&komut, "Wi-Fi düzelmedi");
                        }
                        WifiAdim::Bekle => {}
                    }
                } else {
                    // Modeme ulaşılıyor ama internet yok: sağlayıcı kesintisi, yalnız kaydet.
                    self.kesinti_ac("internet", s);
                }

                // Dışarıdan bekçi.
                if r.internet && !a.ping_adresi.is_empty() && s.saturating_sub(son_ping) >= a.ping_dk as u64 * 60 - 5 {
                    son_ping = s;
                    let url = a.ping_adresi.clone();
                    let sonuc = tokio::task::spawn_blocking(move || ping_at(&url)).await.unwrap_or_else(|e| Err(e.to_string()));
                    let mut d = kilit(&self.durum);
                    match sonuc {
                        Ok(()) => {
                            d.ping_son = Some(crate::gunluk::zaman_damgasi());
                            d.ping_hata = None;
                        }
                        Err(e) => {
                            if d.ping_hata.is_none() {
                                uyari!("Bekçi: adrese istek atılamadı: {e}");
                            }
                            d.ping_hata = Some(e);
                        }
                    }
                }

                if r.internet {
                    self.bildir(&isler.telegram).await;
                }
            }

            // Bakım ve yt-dlp güncellemesi: 5 dakikada bir bakılır.
            if tur % 10 == 2 {
                let (son_bakim, son_ytdlp) = {
                    let k = kilit(&self.kayit);
                    (k.son_bakim, k.son_ytdlp)
                };
                let (_, saat) = gun_saat(s);
                if saat == 5 && s.saturating_sub(son_ytdlp) > 20 * 3600 && isler.video.hazir() && isler.suren().await.is_none() {
                    kilit(&self.kayit).son_ytdlp = s;
                    self.kaydet();
                    match isler.video.guncelle().await {
                        Ok(m) => bilgi!("Bekçi: günlük yt-dlp denetimi: {m}"),
                        Err(e) => uyari!("Bekçi: yt-dlp güncellenemedi: {e}"),
                    }
                }
                if bakim_zamani(&a, s, son_bakim, acik_kalma_sn()) {
                    if let Some(neden) = isler.suren().await {
                        kilit(&self.durum).bakim_notu = tf!("Bakım bekliyor: {neden}.", "Maintenance waiting: {neden}.");
                    } else {
                        let ytdlp = if isler.video.hazir() {
                            match isler.video.guncelle().await {
                                Ok(m) => m,
                                Err(e) => tf!("yt-dlp güncellenemedi ({e})", "yt-dlp could not be updated ({e})"),
                            }
                        } else {
                            String::new()
                        };
                        {
                            let mut k = kilit(&self.kayit);
                            k.son_bakim = s;
                            k.son_ytdlp = s;
                            let ek = if ytdlp.is_empty() { String::new() } else { format!(" {ytdlp}.") };
                            k.bekleyen.push(tf!("🧹 Haftalık bakım yapıldı: telefon yeniden başlatıldı.", "🧹 Weekly maintenance done: the phone was restarted.") + &ek);
                        }
                        self.yeniden_baslat(&komut, "haftalık bakım");
                    }
                }
            }

            // Son görülme: dakikada bir diske (ani kapanmada kapalı süre en çok 1 dk şaşar).
            kilit(&self.kayit).son_gorulme = s;
            if tur.is_multiple_of(2) {
                self.kaydet();
            }
        }
        if saat_gecerli(simdi()) {
            kilit(&self.kayit).son_gorulme = simdi();
        }
        self.kaydet();
    }
}

fn ping_at(url: &str) -> Result<(), String> {
    let ajan: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent(concat!("redmi-sunucu/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    ajan.get(url).call().map(|_| ()).map_err(|e| e.to_string())
}

fn panel_yanitliyor(port: u16) -> bool {
    use std::io::{Read, Write};
    let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_secs(5)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    if s.write_all(b"GET /saglik HTTP/1.0\r\nHost: localhost\r\n\r\n").is_err() {
        return false;
    }
    let mut y = String::new();
    let _ = s.read_to_string(&mut y);
    y.starts_with("HTTP/1.") && y.contains(" 200") && y.ends_with("tamam")
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn gun_ve_saat() {
        // 2026-12-14 Pazartesi 00:30 Türkiye = 2026-12-13 21:30 UTC
        let t = 1_797_197_400;
        let (g, s) = gun_saat(t);
        assert_eq!((g, s), (0, 0));
        assert_eq!(gun_saat(t - 3600).0, 6);
    }

    #[test]
    fn saat_yazimi() {
        let t = 1_797_198_000; // 2026-12-13 21:40 UTC = 14.12 00:40 TR
        assert_eq!(saat_yaz(t, t), "00:40");
        assert_eq!(saat_yaz(t - 3600, t), "13.12 23:40");
        assert_eq!(sure_yaz(45 * 60), "45 dk");
        assert_eq!(sure_yaz(2 * 3600 + 60), "2 sa 1 dk");
    }

    #[test]
    fn modem_adresi() {
        let c = "default via 10.0.0.1 dev rmnet0 table rmnet0 proto static\n\
                 default via 192.168.1.1 dev wlan0 table wlan0 proto static\n\
                 192.168.1.0/24 dev wlan0 table wlan0 proto static scope link\n";
        assert_eq!(modem_adresi_coz(c, "wlan0"), Some(Ipv4Addr::new(192, 168, 1, 1)));
        assert_eq!(modem_adresi_coz("", "wlan0"), None);
    }

    #[test]
    fn wifi_karar_sinirlari() {
        let a = BekciAyar::default();
        let mut d = WifiDurumu { kesinti_sn: 100, son_toparlamadan_sn: 10_000, toparlama: 0, acik_kalma_sn: 10_000, son_yeniden_baslatmadan_sn: 100_000, elektrik_var: true };
        assert_eq!(wifi_karari(&a, &d), WifiAdim::Bekle);
        d.kesinti_sn = 200;
        assert_eq!(wifi_karari(&a, &d), WifiAdim::Toparla);
        // Toparlamadan hemen sonra yeniden toparlamaz.
        d.toparlama = 1;
        d.son_toparlamadan_sn = 60;
        assert_eq!(wifi_karari(&a, &d), WifiAdim::Bekle);
        // İki toparlama + 20 dk: yeniden başlatır.
        d.toparlama = 3;
        d.kesinti_sn = 1300;
        assert_eq!(wifi_karari(&a, &d), WifiAdim::YenidenBaslat);
        // Elektrik yoksa (modem de kapalıdır) yeniden başlatmaz.
        d.elektrik_var = false;
        assert_eq!(wifi_karari(&a, &d), WifiAdim::Bekle);
        d.elektrik_var = true;
        // 6 saatte bir kezden fazla değil; açılışın ilk yarım saatinde değil.
        d.son_yeniden_baslatmadan_sn = 3600;
        assert_eq!(wifi_karari(&a, &d), WifiAdim::Bekle);
        d.son_yeniden_baslatmadan_sn = 100_000;
        d.acik_kalma_sn = 600;
        assert_eq!(wifi_karari(&a, &d), WifiAdim::Bekle);
        // Kapalıysa hiçbir şey yapmaz.
        let kapali = BekciAyar { wifi_bekcisi: false, ..Default::default() };
        assert_eq!(wifi_karari(&kapali, &WifiDurumu { kesinti_sn: 5000, son_toparlamadan_sn: 5000, toparlama: 0, acik_kalma_sn: 9999, son_yeniden_baslatmadan_sn: 99999, elektrik_var: true }), WifiAdim::Bekle);
    }

    #[test]
    fn bakim_karari() {
        let a = BekciAyar::default(); // Pazar 04:00
        // 2026-12-20 Pazar 04:30 TR = 2026-12-20 01:30 UTC
        let pazar = 1_797_730_200;
        assert_eq!(gun_saat(pazar), (6, 4));
        assert!(bakim_zamani(&a, pazar, 0, 86400));
        assert!(!bakim_zamani(&a, pazar, pazar - 86400, 86400)); // dün yapıldı
        assert!(!bakim_zamani(&a, pazar, 0, 3600)); // yeni açıldı
        assert!(!bakim_zamani(&a, pazar + 3 * 3600, 0, 86400)); // 07:30, pencere geçti
        assert!(!bakim_zamani(&BekciAyar { haftalik_bakim: false, ..Default::default() }, pazar, 0, 86400));
    }

    #[test]
    fn mesajlar() {
        let s = 1_797_198_000;
        let k = Kesinti { tur: "internet".into(), basla: s - 600, bitis: Some(s), ..Default::default() };
        assert!(kesinti_mesaji(&k, s).unwrap().contains("10 dk"));
        let kisa = Kesinti { tur: "internet".into(), basla: s - 60, bitis: Some(s), ..Default::default() };
        assert_eq!(kesinti_mesaji(&kisa, s), None);
        let acik = Kesinti { tur: "elektrik".into(), basla: s - 600, bitis: None, ..Default::default() };
        assert_eq!(kesinti_mesaji(&acik, s), None);
        let e = Kesinti { tur: "elektrik".into(), basla: s - 2700, bitis: Some(s), not: "Pil %80 → %62.".into(), ..Default::default() };
        let m = kesinti_mesaji(&e, s).unwrap();
        assert!(m.contains("13.12 23:55–00:40") && m.contains("45 dk") && m.contains("%62"), "{m}");
    }

    #[test]
    fn ayar_dogrulama() {
        assert!(BekciAyar::default().dogrula().is_ok());
        assert!(BekciAyar { ping_adresi: "http://x".into(), ..Default::default() }.dogrula().is_err());
        assert!(BekciAyar { ping_adresi: "https://hc-ping.com/abc".into(), ..Default::default() }.dogrula().is_ok());
        assert!(BekciAyar { ping_dk: 0, ..Default::default() }.dogrula().is_err());
    }

    #[test]
    fn kapali_kalma_ve_geri_alma_kaydi() {
        let d = tempfile::tempdir().unwrap();
        let s = simdi();
        let kayit = Kayit {
            son_gorulme: s - 3600,
            kesintiler: vec![Kesinti { tur: "elektrik".into(), basla: s - 4000, ..Default::default() }],
            ..Default::default()
        };
        std::fs::write(d.path().join("bekci.json"), serde_json::to_string(&kayit).unwrap()).unwrap();
        std::fs::write(d.path().join("geri-alindi"), "v0.9.20|v0.9.19|123").unwrap();
        let b = Bekci::yeni(d.path());
        let k = kilit(&b.kayit);
        assert_eq!(k.kesintiler[0].bitis, Some(s - 3600));
        assert_eq!(k.kesintiler[1].tur, "kapali");
        assert!(k.bekleyen[0].contains("v0.9.20") && k.bekleyen[0].contains("v0.9.19"));
        assert!(!d.path().join("geri-alindi").exists());
        drop(k);
        // Planlı yeniden başlatmada kapalı kaydı yok.
        let d2 = tempfile::tempdir().unwrap();
        let kayit = Kayit { son_gorulme: s - 400, son_yeniden_baslatma: s - 450, ..Default::default() };
        std::fs::write(d2.path().join("bekci.json"), serde_json::to_string(&kayit).unwrap()).unwrap();
        assert!(kilit(&Bekci::yeni(d2.path()).kayit).kesintiler.is_empty());
    }

    #[test]
    fn acilista_eski_saat_kayit_bozmaz() {
        // Telefonda görüldü: açılışta saat 2023'tü, Wi-Fi kesintisi "26824 sa" diye kaydedildi.
        assert!(!saat_gecerli(1_700_726_623)); // 2023-11-23
        assert!(saat_gecerli(1_797_280_000));
        let mut k = Kayit { son_gorulme: 1_797_280_000, ..Default::default() };
        acilis_hesabi(&mut k, 1_797_280_000 + 1000);
        assert_eq!(k.kesintiler[0].tur, "kapali");
        assert_eq!(k.kesintiler[0].bitis, Some(1_797_281_000));
    }

    #[test]
    fn panel_saglik_denetimi() {
        let dinleyici = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = dinleyici.local_addr().unwrap().port();
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut c, _) = dinleyici.accept().unwrap();
            let mut b = [0u8; 256];
            let _ = c.read(&mut b);
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\ntamam");
        });
        assert!(panel_yanitliyor(port));
        assert!(!panel_yanitliyor(1));
    }
}
