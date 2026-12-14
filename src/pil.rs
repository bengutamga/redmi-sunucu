//! Pil okuma ve şarj koruması.
//! Root ile sysfs'teki şarj kontrol dosyasına yazarak şarjı açar/kapatır.
//! Pil alt_sinir'a inince şarj açılır, ust_sinir'a çıkınca ya da sıcaklık
//! max_sicaklik'ı geçince kesilir. Program kapanırken şarj her zaman geri açılır.

use crate::ayar::PilAyar;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Bilinen şarj kontrol dosyaları: (yol, şarj açık değeri, şarj kapalı değeri).
/// Yol "/" ile başlamıyorsa power_supply altındadır; `*` ve `?` joker olarak kullanılabilir.
/// Sıra önemlidir; ilk bulunan kullanılır. İlk altısı eski sürümlerden; sonrakiler ACC'nin
/// (github.com/VR-25/acc, install/ctrl-files.sh) tek dosyalı şarj anahtarı listesinden alınmıştır.
pub const ADAYLAR: &[(&str, &str, &str)] = &[
    ("battery/input_suspend", "0", "1"),
    ("battery/battery_charging_enabled", "1", "0"),
    ("battery/charging_enabled", "1", "0"),
    ("battery/charge_disable", "0", "1"),
    ("battery/store_mode", "0", "1"),
    ("main/charge_enabled", "1", "0"),
    // ACC listesi
    ("*/*charging_enable*", "1", "0"),
    ("*/*disable_charg*", "0", "1"),
    ("*/charge_enabled", "1", "0"),
    ("*/charger_control", "1", "0"),
    ("*/charging_state", "enabled", "disabled"),
    ("*/enable_charg*", "1", "0"),
    ("*/input_suspend", "0", "1"),
    ("battery/batt_slate_mode", "0", "1"),
    ("battery/battery_input_suspend", "0", "1"),
    ("battery/device/Charging_Enable", "1", "0"),
    ("battery/op_disable_charge", "0", "1"),
    ("battery_ext/smart_charging_interruption", "0", "1"),
    ("idt/pin_enabled", "1", "0"),
    ("battery/ChargerEnable", "1", "0"),
    ("/proc/*disable_chrg", "0", "1"),
    ("/sys/class/asuslib/charger_limit_en", "0", "1"),
    ("/sys/class/asuslib/charging_suspend_en", "0", "1"),
    ("/sys/class/battchg_ext/*charge_disable", "0", "1"),
    ("/sys/class/battchg_ext/*input_suspend", "0", "1"),
    ("/sys/class/hw_power/charger/charge_data/enable_charger", "1", "0"),
    ("/sys/class/qcom-battery/charging_enabled", "1", "0"),
    ("/sys/class/qcom-battery/input_suspend", "0", "1"),
    ("/sys/devices/platform/charger/bypass_charger", "0", "1"),
    ("/sys/devices/platform/huawei_charger/enable_charger", "1", "0"),
    ("/sys/devices/platform/lge-unified-nodes/charging_enable", "1", "0"),
    ("/sys/devices/platform/mt-battery/disable_charger", "0", "1"),
    ("/sys/devices/platform/soc/soc:google,charger/charge_disable", "0", "1"),
    ("/sys/devices/platform/soc/soc:oplus,chg_intf/oplus_chg/battery/*charging_enable", "1", "0"),
    ("/sys/devices/virtual/oplus_chg/battery/*charging_enable", "1", "0"),
    ("/sys/devices/platform/battery/ChargerEnable", "1", "0"),
    ("/sys/kernel/debug/google_charger/chg_suspend", "0", "1"),
    ("/sys/kernel/debug/google_charger/input_suspend", "0", "1"),
    ("/sys/module/pm*_charger/parameters/disabled", "0", "1"),
];

/// Şarj akımı sınırı dosyaları (mikroamper). Sıra önemlidir; yazılabilen ilk dosya kullanılır.
/// ACC'nin akım dosyası listesi (ls_curr_ctrl_files) temel alındı; Redmi Note 10 Pro'da
/// battery/constant_charge_current_max salt okunur, main/force_main_fcc yazılabilir.
pub const AKIM_ADAYLARI: &[&str] = &[
    "battery/constant_charge_current_max",
    "main/force_main_fcc",
    "battery/constant_charge_current",
    "*/constant_charge_current_max",
    "/sys/class/qcom-battery/restrict*_cur*",
    "*/restrict*_cur*",
    "*/fast_charge_current",
    "*/thermal_input_current",
];

/// `*` ve `?` jokerli basit eşleme.
fn joker_eslesir(desen: &str, ad: &str) -> bool {
    let (d, a): (Vec<char>, Vec<char>) = (desen.chars().collect(), ad.chars().collect());
    let (mut i, mut j, mut yildiz, mut geri) = (0, 0, None, 0);
    while j < a.len() {
        if i < d.len() && (d[i] == '?' || d[i] == a[j]) {
            i += 1;
            j += 1;
        } else if i < d.len() && d[i] == '*' {
            yildiz = Some(i);
            geri = j;
            i += 1;
        } else if let Some(y) = yildiz {
            i = y + 1;
            geri += 1;
            j = geri;
        } else {
            return false;
        }
    }
    d[i..].iter().all(|c| *c == '*')
}

/// Jokerli yolu gerçek dosyalara açar (sıralı). Mutlak değilse `kok` altında aranır.
pub fn yol_ac(kok: &Path, desen: &str) -> Vec<PathBuf> {
    let (mut adaylar, parcalar) = if let Some(m) = desen.strip_prefix('/') {
        (vec![PathBuf::from("/")], m)
    } else {
        (vec![kok.to_path_buf()], desen)
    };
    for parca in parcalar.split('/').filter(|p| !p.is_empty()) {
        let mut yeni = Vec::new();
        for a in &adaylar {
            if parca.contains(['*', '?']) {
                let Ok(okur) = std::fs::read_dir(a) else { continue };
                let mut adlar: Vec<String> = okur.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                adlar.sort();
                yeni.extend(adlar.into_iter().filter(|ad| joker_eslesir(parca, ad)).map(|ad| a.join(ad)));
            } else {
                yeni.push(a.join(parca));
            }
        }
        adaylar = yeni;
    }
    adaylar.into_iter().filter(|p| p.is_file()).collect()
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct PilDurumu {
    pub yuzde: Option<u8>,
    pub sicaklik: Option<f32>,
    /// Çekirdeğin bildirdiği durum: Charging, Discharging, Not charging, Full...
    pub durum: Option<String>,
    pub saglik: Option<String>,
    pub voltaj_mv: Option<u32>,
    /// Program şarja izin veriyor mu.
    pub sarj_izni: bool,
    /// Kullanılan kontrol dosyası (yoksa koruma pasif).
    pub kontrol_dosyasi: Option<String>,
    pub koruma_aktif: bool,
    pub son_karar: String,
    /// Şarj kablosu takılı mı (usb/present). Şarj koruması şarjı durdursa da takılıysa true.
    pub kablo: Option<bool>,
    /// Şarj kaynağının türü (usb/real_type): USB = bilgisayar portu, USB_DCP/USB_PD/... = şarj aleti.
    pub kaynak: Option<String>,
    /// Pilin anlık akımı (mA, battery/current_now; işaret cihaza göre değişir).
    pub akim_ma: Option<i32>,
    /// Şarj aletinden çekilen akım (mA, usb/input_current_now).
    pub giris_akim_ma: Option<i32>,
    /// Paneldeki akım sınırı (mA, 0 = sınırsız).
    pub akim_siniri_ma: u32,
    /// Akım sınırı için kullanılan dosya (yoksa sınır uygulanamaz).
    pub akim_dosyasi: Option<String>,
    /// Akım dosyasındaki şu anki değer (mA).
    pub akim_dosya_ma: Option<u32>,
    /// Boşta kipinde mi (şarj aleti besliyor, pil sabit gerilimde).
    pub bosta: bool,
    /// Boşta kipinde pilin tutulduğu gerilim (mV).
    pub bosta_mv: Option<u32>,
    /// Boşta kipi bu telefonda kullanılabiliyor mu (gerilim dosyası var ve işe yarıyor).
    pub bosta_kullanilabilir: bool,
}

/// Boşta kipi için pilin en yüksek gerilim dosyası (mikrovolt). ACC'nin "voltage control" yöntemi:
/// sınır pilin o anki gerilimine indirilince şarj aleti telefonu besler, pil o gerilimde kalır.
/// Redmi Note 10 Pro'da battery_charging_enabled=0 ve force_main_fcc=0 boşta vermedi (ilki şarjı
/// durdurmadı, ikincisi girişi de kesti); voltage_max=3,91 V'de pil 0 mA ile 80 mA arasında sabit kaldı.
pub const GERILIM_ADAYLARI: &[&str] = &["battery/voltage_max", "battery/batt_vmax", "battery/voltage_max_design_override"];

#[derive(Debug, Clone)]
pub struct GerilimKontrol {
    pub yol: PathBuf,
    /// Telefonun kendi değeri (geri yazılır).
    pub ozgun: u64,
}

impl GerilimKontrol {
    pub fn oku(&self) -> Option<u64> {
        oku(&self.yol).and_then(|s| s.parse().ok())
    }
    pub fn yaz(&self, uv: u64) -> std::io::Result<()> {
        std::fs::write(&self.yol, uv.to_string())
    }
}

/// Yazılabilen gerilim dosyasını bulur. Özgün değer `kayit` dosyasında saklanır: program boşta kipindeyken
/// kapanırsa dosyada düşük değer kalır; açılışta saklanan özgün değer kullanılır.
pub fn gerilim_bul(kok: &Path, kayit: &Path) -> Option<GerilimKontrol> {
    let yol = GERILIM_ADAYLARI.iter().flat_map(|d| yol_ac(kok, d)).next()?;
    let simdiki: u64 = oku(&yol)?.parse().ok().filter(|v| *v > 3_000_000)?;
    let saklanan: Option<u64> = oku(kayit).and_then(|s| s.parse().ok()).filter(|v| *v > 3_000_000);
    let ozgun = match saklanan {
        Some(s) if s > simdiki => s,
        _ => simdiki,
    };
    std::fs::write(&yol, simdiki.to_string()).ok()?;
    let _ = std::fs::write(kayit, ozgun.to_string());
    Some(GerilimKontrol { yol, ozgun })
}

/// Boşta kipinde tutulacak gerilim: pilin o anki gerilimi, 10 mV'a yuvarlanıp güvenli aralığa sıkıştırılır.
pub fn bosta_hedefi(voltaj_uv: u64, ozgun: u64) -> u64 {
    ((voltaj_uv / 10_000) * 10_000).clamp(3_600_000, 4_350_000).min(ozgun)
}

/// Kablo takılı mı: bulunan ilk bilgi dosyalarından biri "1" ise takılı.
fn kablo_oku(kok: &Path) -> Option<bool> {
    let mut bulundu = false;
    for f in ["usb/present", "usb/online", "ac/online", "wireless/online", "dc/present"] {
        if let Some(v) = oku(&kok.join(f)) {
            bulundu = true;
            if v == "1" {
                return Some(true);
            }
        }
    }
    bulundu.then_some(false)
}

#[derive(Debug, Clone)]
pub struct Kontrol {
    pub yol: PathBuf,
    pub acik: String,
    pub kapali: String,
}

impl Kontrol {
    pub fn sarj_ayarla(&self, acik: bool) -> std::io::Result<()> {
        let deger = if acik { &self.acik } else { &self.kapali };
        std::fs::write(&self.yol, deger)
    }
    pub fn mevcut(&self) -> Option<bool> {
        let v = std::fs::read_to_string(&self.yol).ok()?;
        let v = v.trim();
        if v == self.acik {
            Some(true)
        } else if v == self.kapali {
            Some(false)
        } else {
            None
        }
    }
}

fn oku(yol: &Path) -> Option<String> {
    std::fs::read_to_string(yol)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn oku_pil(kok: &Path) -> PilDurumu {
    let b = kok.join("battery");
    let yuzde = oku(&b.join("capacity")).and_then(|s| s.parse::<u8>().ok());
    // power_supply 'temp' değeri 0.1 °C birimindedir (ör. 312 = 31.2 °C).
    let sicaklik = oku(&b.join("temp"))
        .and_then(|s| s.parse::<f32>().ok())
        .map(|t| t / 10.0);
    let voltaj_mv = oku(&b.join("voltage_now"))
        .and_then(|s| s.parse::<u64>().ok())
        .map(|uv| if uv > 100_000 { (uv / 1000) as u32 } else { uv as u32 });
    PilDurumu {
        yuzde,
        sicaklik,
        durum: oku(&b.join("status")),
        saglik: oku(&b.join("health")),
        voltaj_mv,
        kablo: kablo_oku(kok),
        kaynak: oku(&kok.join("usb/real_type")).filter(|t| t != "Unknown"),
        akim_ma: oku(&b.join("current_now")).and_then(|s| s.parse::<i64>().ok()).map(|ua| (ua / 1000) as i32),
        giris_akim_ma: oku(&kok.join("usb/input_current_now")).and_then(|s| s.parse::<i64>().ok()).map(|ua| (ua / 1000) as i32),
        ..Default::default()
    }
}

// ---------- Şarj uyarıları (Telegram) ----------

/// Uyarı kararı için hafıza.
#[derive(Debug, Default)]
pub struct UyariHafiza {
    /// Kabul edilmiş (iki okumada aynı çıkmış) kablo durumu.
    kablo: Option<bool>,
    /// Son okuma (kararsızlığı süzmek için).
    aday: Option<bool>,
    /// Gönderilen düşük pil uyarısı: 0 yok, 1 = %20, 2 = %10.
    dusuk: u8,
}

/// Bilgisayar portu mu: Qualcomm "USB" (SDP) ya da "USB_CDP" bildirir.
pub fn bilgisayar_portu(kaynak: Option<&str>) -> bool {
    matches!(kaynak, Some("USB") | Some("USB_CDP"))
}

/// Saf karar: bu okumada gönderilecek uyarılar. İlk kararlı okumada uyarı yok (açılışta gürültü olmasın).
pub fn uyari_adimi(h: &mut UyariHafiza, kablo: Option<bool>, yuzde: Option<u8>, kaynak: Option<&str>) -> Vec<String> {
    let mut mesajlar = Vec::new();
    let yuzde_metni = yuzde.map(|y| format!("%{y}")).unwrap_or_else(|| "bilinmiyor".into());
    if kablo.is_some() && kablo == h.aday && kablo != h.kablo {
        if let (Some(eski), Some(yeni)) = (h.kablo, kablo) {
            if eski && !yeni {
                mesajlar.push(tf!("🔌 Şarj kablosu çıkarıldı. Pil {yuzde_metni}. Takılmazsa telefon pili bitince kapanır (sunucu da durur).", "🔌 Charging cable unplugged. Battery {yuzde_metni}. If it is not plugged in, the phone will turn off when the battery runs out (and so will the server)."
                ));
            } else if !eski && yeni {
                let mut m = tf!("🔌 Şarj kablosu takıldı. Pil {yuzde_metni}.", "🔌 Charging cable plugged in. Battery {yuzde_metni}.");
                if bilgisayar_portu(kaynak) {
                    m.push_str(t!(" Not: bilgisayarın USB portuna takılı; bilgisayar kapanınca şarj da kesilir. Duvar şarj aleti daha güvenli.", " Note: it is plugged into the computer's USB port; charging stops when the computer turns off. A wall charger is safer."));
                }
                mesajlar.push(m);
            }
        }
        h.kablo = kablo;
    }
    h.aday = kablo;
    if let Some(y) = yuzde {
        let seviye = if y <= 10 { 2 } else if y <= 20 { 1 } else { 0 };
        if seviye > h.dusuk {
            let durum = if h.kablo == Some(true) {
                t!("Kablo takılı ama pil azalıyor: şarj aleti telefonun harcadığını karşılamıyor (bilgisayar portu zayıf ya da kapalı olabilir).", "The cable is plugged in but the battery is dropping: the charger does not cover what the phone uses (the computer port may be weak or off).")
            } else {
                t!("Şarj kablosu takılı değil.", "The charging cable is not plugged in.")
            };
            mesajlar.push(tf!("🪫 Pil düşük: %{y}. {durum} Pil biterse sunucu kapanır.", "🪫 Battery low: {y}%. {durum} The server will stop if the battery runs out."));
            h.dusuk = seviye;
        } else if y >= 30 {
            h.dusuk = 0;
        }
    }
    mesajlar
}

/// Pil durumunu izleyip kablo çıkarılınca/takılınca ve pil azalınca Telegram'dan sahibine yazar.
pub async fn uyari_dongusu(durum: PaylasilanPil, telegram: crate::telegram::Telegram, mut kapat: tokio::sync::watch::Receiver<bool>) {
    let mut h = UyariHafiza::default();
    let mut aralik = tokio::time::interval(std::time::Duration::from_secs(20));
    loop {
        tokio::select! {
            _ = aralik.tick() => {}
            _ = kapat.changed() => break,
        }
        let (kablo, yuzde, kaynak) = {
            let p = durum.lock().unwrap_or_else(|e| e.into_inner());
            (p.kablo, p.yuzde, p.kaynak.clone())
        };
        for m in uyari_adimi(&mut h, kablo, yuzde, kaynak.as_deref()) {
            bilgi!("Pil uyarısı: {m}");
            telegram.sahibe_yaz(&m).await;
        }
    }
}

/// Elle verilen ya da otomatik bulunan kontrol dosyası.
pub fn kontrol_bul(ayar: &PilAyar) -> Option<Kontrol> {
    if let Some(elle) = &ayar.kontrol_dosyasi {
        // Biçim: "yol" ya da "yol:acik:kapali"
        let parcalar: Vec<&str> = elle.split(':').collect();
        let (yol, acik, kapali) = match parcalar.as_slice() {
            [y] => {
                let aday = ADAYLAR.iter().find(|(a, _, _)| y.ends_with(a));
                match aday {
                    Some((_, a, k)) => (*y, *a, *k),
                    None => (*y, "1", "0"),
                }
            }
            [y, a, k] => (*y, *a, *k),
            _ => return None,
        };
        let yol = if Path::new(yol).is_absolute() {
            PathBuf::from(yol)
        } else {
            ayar.sysfs_kok.join(yol)
        };
        return yol.exists().then(|| Kontrol {
            yol,
            acik: acik.into(),
            kapali: kapali.into(),
        });
    }
    ADAYLAR.iter().find_map(|(desen, acik, kapali)| {
        yol_ac(&ayar.sysfs_kok, desen).into_iter().next().map(|yol| Kontrol {
            yol,
            acik: (*acik).into(),
            kapali: (*kapali).into(),
        })
    })
}

/// Şarj akımı sınırı için kullanılan dosya ve ilk (özgün) değeri.
#[derive(Debug, Clone)]
pub struct AkimKontrol {
    pub yol: PathBuf,
    pub ozgun: u64,
}

impl AkimKontrol {
    pub fn oku(&self) -> Option<u64> {
        oku(&self.yol).and_then(|s| s.parse().ok())
    }
    pub fn yaz(&self, ua: u64) -> std::io::Result<()> {
        std::fs::write(&self.yol, ua.to_string())
    }
}

/// Yazılabilen ilk akım dosyasını bulur: dosyaya kendi değeri geri yazılarak denenir (değer değişmez).
pub fn akim_bul(kok: &Path) -> Option<AkimKontrol> {
    AKIM_ADAYLARI.iter().flat_map(|d| yol_ac(kok, d)).find_map(|yol| {
        let deger: u64 = oku(&yol)?.parse().ok().filter(|v| *v > 0)?;
        std::fs::write(&yol, deger.to_string()).ok()?;
        Some(AkimKontrol { yol, ozgun: deger })
    })
}

/// Paneldeki şarj akımı sınırı (mA, 0 = sınırsız). `pil.json` dosyasında saklanır.
#[derive(Clone)]
pub struct AkimAyari {
    deger: Arc<Mutex<u32>>,
    dosya: PathBuf,
}

impl AkimAyari {
    pub fn yukle(veri_klasoru: &Path) -> Self {
        let dosya = veri_klasoru.join("pil.json");
        let deger = std::fs::read_to_string(&dosya)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v.get("akim_ma")?.as_u64())
            .unwrap_or(0) as u32;
        AkimAyari { deger: Arc::new(Mutex::new(deger)), dosya }
    }
    pub fn al(&self) -> u32 {
        *self.deger.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn ayarla(&self, ma: u32) -> Result<(), String> {
        if ma != 0 && !(100..=10_000).contains(&ma) {
            return Err(t!("Akım 100 ile 10000 mA arasında olmalı (0 = sınırsız).", "Current must be between 100 and 10000 mA (0 = no limit).").into());
        }
        std::fs::write(&self.dosya, serde_json::json!({ "akim_ma": ma }).to_string()).map_err(|e| e.to_string())?;
        *self.deger.lock().unwrap_or_else(|e| e.into_inner()) = ma;
        Ok(())
    }
}

/// Saf karar: akım dosyasına yazılacak değer (yoksa None).
/// `uygulandi`: sınır daha önce yazıldı mı (sınır kaldırılınca özgün değer bir kez geri yazılır).
pub fn akim_karari(sinir_ma: u32, ozgun: u64, mevcut: Option<u64>, uygulandi: bool) -> Option<u64> {
    let hedef = if sinir_ma > 0 {
        (sinir_ma as u64 * 1000).min(ozgun)
    } else if uygulandi {
        ozgun
    } else {
        return None;
    };
    (mevcut != Some(hedef)).then_some(hedef)
}

/// Saf karar fonksiyonu: şarja izin verilsin mi?
/// `sicak_kesti`: önceki kapatma sıcaklık yüzünden miydi.
pub fn karar(
    ayar: &PilAyar,
    yuzde: u8,
    sicaklik: Option<f32>,
    onceki: bool,
    sicak_kesti: bool,
) -> (bool, bool, &'static str) {
    if let Some(t) = sicaklik {
        if t >= ayar.max_sicaklik {
            return (false, true, t!("sıcaklık sınırı aşıldı, şarj kesildi", "temperature limit exceeded, charging stopped"));
        }
        if sicak_kesti {
            if t > ayar.max_sicaklik - 3.0 {
                return (false, true, t!("pil soğuması bekleniyor", "waiting for the battery to cool down"));
            }
            if yuzde < ayar.ust_sinir {
                return (true, false, t!("pil soğudu, şarj yeniden açıldı", "battery cooled down, charging turned back on"));
            }
        }
    }
    if yuzde >= ayar.ust_sinir {
        (false, false, t!("üst sınıra ulaşıldı, şarj kesildi", "upper limit reached, charging stopped"))
    } else if yuzde <= ayar.alt_sinir {
        (true, false, t!("alt sınıra inildi, şarj açık", "lower limit reached, charging on"))
    } else if onceki {
        (true, false, t!("aralıkta, şarj ediliyor", "in range, charging"))
    } else {
        (false, false, t!("aralıkta, şarj bekliyor", "in range, waiting to charge"))
    }
}

pub type PaylasilanPil = Arc<Mutex<PilDurumu>>;

/// Arka planda çalışan pil koruma döngüsü.
pub async fn dongu(ayar: PilAyar, akim_ayari: AkimAyari, durum: PaylasilanPil, mut kapat: tokio::sync::watch::Receiver<bool>) {
    let kontrol = if ayar.aktif { kontrol_bul(&ayar) } else { None };
    let akim = akim_bul(&ayar.sysfs_kok);
    match &akim {
        Some(a) => bilgi!("Şarj akımı dosyası: {} (özgün {} mA)", a.yol.display(), a.ozgun / 1000),
        None => bilgi!("Şarj akımı sınırı: yazılabilir akım dosyası bulunamadı."),
    }
    let mut akim_uygulandi = false;
    let gerilim_kaydi = akim_ayari.dosya.with_file_name("pil-ozgun-gerilim.txt");
    let gerilim = if ayar.aktif && ayar.bosta_kipi && kontrol.is_some() { gerilim_bul(&ayar.sysfs_kok, &gerilim_kaydi) } else { None };
    if let Some(g) = &gerilim {
        bilgi!("Boşta kipi: {} kullanılacak (özgün {} mV).", g.yol.display(), g.ozgun / 1000);
        if g.oku() != Some(g.ozgun) {
            let _ = g.yaz(g.ozgun);
        }
    }
    // Boşta hedefi (µV); None = normal sınır. bosta_bozuk: boşta kipi işe yaramadı, eski yönteme dönüldü.
    let mut bosta_hedef: Option<u64> = None;
    let mut bosta_bozuk = false;
    let mut bosta_giris_yuzde: u8 = 0;
    let mut onceki_bosta = false;
    match (&kontrol, ayar.aktif) {
        (Some(k), _) => bilgi!("Pil koruması: {} kullanılıyor (%{}-%{})", k.yol.display(), ayar.alt_sinir, ayar.ust_sinir),
        (None, true) => uyari!("Pil koruması: şarj kontrol dosyası bulunamadı, koruma pasif. 'redmi-sunucu pil-test' ile kontrol edin."),
        (None, false) => bilgi!("Pil koruması ayarlardan kapalı."),
    }
    // Başlangıçta şarj açık kabul edilir; ilk karar aşağıda verilir.
    let mut sarj_izni = kontrol.as_ref().and_then(|k| k.mevcut()).unwrap_or(true);
    let mut sicak_kesti = false;
    let mut son_yazilan: Option<bool> = None;
    let mut aralik = tokio::time::interval(std::time::Duration::from_secs(ayar.aralik_sn));
    loop {
        tokio::select! {
            _ = aralik.tick() => {}
            _ = kapat.changed() => break,
        }
        let mut oku_d = oku_pil(&ayar.sysfs_kok);
        let mut karar_metni = String::from(t!("koruma pasif", "protection inactive"));
        if let (Some(k), Some(yuzde)) = (&kontrol, oku_d.yuzde) {
            let (izin, sicak, neden) = karar(&ayar, yuzde, oku_d.sicaklik, sarj_izni, sicak_kesti);
            sicak_kesti = sicak;
            karar_metni = neden.to_string();
            // Boşta kipi: üst sınırda (sıcaklık değilse) giriş açık kalır, pil gerilimi sabitlenir.
            let bosta = !izin && !sicak && !bosta_bozuk && gerilim.is_some();
            if let Some(g) = &gerilim {
                if bosta && bosta_hedef.is_some() && yuzde >= bosta_giris_yuzde.saturating_add(3) {
                    uyari!("Boşta kipi işe yaramadı (pil boştayken %{bosta_giris_yuzde}'den %{yuzde}'e çıktı); şarj girişini kesme yöntemine dönülüyor.");
                    bosta_bozuk = true;
                }
                let bosta = bosta && !bosta_bozuk;
                let hedef = if bosta {
                    if bosta_hedef.is_none() {
                        bosta_giris_yuzde = yuzde;
                    }
                    *bosta_hedef.get_or_insert_with(|| bosta_hedefi(oku_d.voltaj_mv.unwrap_or(0) as u64 * 1000, g.ozgun))
                } else {
                    bosta_hedef = None;
                    g.ozgun
                };
                if g.oku() != Some(hedef) {
                    match g.yaz(hedef) {
                        Ok(()) if bosta => bilgi!("Pil %{yuzde}: boşta kipi, pil {} mV'ta tutuluyor (şarj aleti besliyor).", hedef / 1000),
                        Ok(()) => {}
                        Err(e) => {
                            hata!("Gerilim dosyasına yazılamadı ({}): {e}", g.yol.display());
                            bosta_bozuk = true;
                        }
                    }
                }
            }
            let bosta = bosta && !bosta_bozuk;
            if bosta {
                karar_metni = t!("üst sınırda: boşta, şarj aleti besliyor, pil dolmuyor ve boşalmıyor", "at the upper limit: idle, the charger powers the phone, the battery neither charges nor drains").into();
            }
            if onceki_bosta && !bosta {
                bilgi!("Pil %{yuzde}: boşta kipi bitti ({neden}).");
            }
            onceki_bosta = bosta;
            oku_d.bosta = bosta;
            oku_d.bosta_mv = bosta_hedef.filter(|_| bosta).map(|h| (h / 1000) as u32);
            oku_d.bosta_kullanilabilir = gerilim.is_some() && !bosta_bozuk;
            // Boşta kipinde şarj girişi açık kalır.
            let karar_izni = izin;
            let izin = izin || bosta;
            // Dosyaya sadece değişince ya da başka biri değiştirdiyse yaz.
            if son_yazilan != Some(izin) || k.mevcut() != Some(izin) {
                match k.sarj_ayarla(izin) {
                    Ok(()) => {
                        if son_yazilan != Some(izin) && !bosta {
                            bilgi!("Pil %{yuzde}: {neden}");
                        }
                        son_yazilan = Some(izin);
                    }
                    Err(e) => {
                        hata!("Şarj kontrol dosyasına yazılamadı ({}): {e}", k.yol.display());
                        karar_metni = tf!("yazma hatası: {e}", "write error: {e}");
                    }
                }
            }
            // Karar hafızası boşta kipinde de "şarj yok" kalır (aralıkta beklesin, yeniden şarja geçmesin).
            sarj_izni = karar_izni;
        } else if kontrol.is_some() {
            karar_metni = t!("pil yüzdesi okunamadı", "could not read the battery level").into();
        }
        let sinir = akim_ayari.al();
        if let Some(a) = &akim {
            let mevcut = a.oku();
            if let Some(h) = akim_karari(sinir, a.ozgun, mevcut, akim_uygulandi) {
                match a.yaz(h) {
                    Ok(()) => {
                        if sinir == 0 {
                            bilgi!("Şarj akımı sınırı kaldırıldı ({} mA).", h / 1000);
                        } else if !akim_uygulandi || mevcut.map(|m| m / 1000) != Some(sinir as u64) {
                            bilgi!("Şarj akımı sınırı: {} mA", h / 1000);
                        }
                    }
                    Err(e) => hata!("Akım dosyasına yazılamadı ({}): {e}", a.yol.display()),
                }
            }
            akim_uygulandi = sinir > 0;
            oku_d.akim_dosyasi = Some(a.yol.display().to_string());
            oku_d.akim_dosya_ma = a.oku().map(|v| (v / 1000) as u32);
        }
        oku_d.akim_siniri_ma = sinir;
        oku_d.sarj_izni = sarj_izni;
        oku_d.kontrol_dosyasi = kontrol.as_ref().map(|k| k.yol.display().to_string());
        oku_d.koruma_aktif = kontrol.is_some();
        oku_d.son_karar = karar_metni;
        *durum.lock().unwrap_or_else(|e| e.into_inner()) = oku_d;
    }
    // Kapanırken akımı özgün değere döndür.
    if let (Some(a), true) = (&akim, akim_uygulandi) {
        let _ = a.yaz(a.ozgun);
    }
    // Kapanırken pilin gerilim sınırını telefonun kendi değerine döndür.
    if let Some(g) = &gerilim {
        if g.oku() != Some(g.ozgun) {
            let _ = g.yaz(g.ozgun);
        }
    }
    // Kapanırken şarjı mutlaka aç: telefon kapalı kalıp ölmesin.
    if let Some(k) = &kontrol {
        match k.sarj_ayarla(true) {
            Ok(()) => bilgi!("Kapanış: şarj yeniden açıldı."),
            Err(e) => hata!("Kapanış: şarj açılamadı: {e}"),
        }
    }
}

/// `pil-test` komutu: kontrol dosyalarını listeler, isteğe bağlı olarak şarjı 10 sn kesip geri açar.
pub fn test_komutu(ayar: &PilAyar, dene: bool) -> i32 {
    let d = oku_pil(&ayar.sysfs_kok);
    println!("Pil: %{:?}  Sıcaklık: {:?} °C  Durum: {:?}", d.yuzde, d.sicaklik, d.durum);
    println!("Bulunan şarj anahtarları ({} desen, ACC listesi dahil):", ADAYLAR.len());
    for (desen, a, k) in ADAYLAR {
        for tam in yol_ac(&ayar.sysfs_kok, desen) {
            println!("  {} -> {} (açık={a}, kapalı={k})", tam.display(), oku(&tam).as_deref().unwrap_or("boş"));
        }
    }
    println!("Bulunan akım dosyaları:");
    for desen in AKIM_ADAYLARI {
        for tam in yol_ac(&ayar.sysfs_kok, desen) {
            println!("  {} -> {}", tam.display(), oku(&tam).as_deref().unwrap_or("boş"));
        }
    }
    match akim_bul(&ayar.sysfs_kok) {
        Some(a) => println!("Akım sınırı için seçilen (yazılabilir): {} ({} mA)", a.yol.display(), a.ozgun / 1000),
        None => println!("Akım sınırı: yazılabilir dosya YOK."),
    }
    let Some(kontrol) = kontrol_bul(ayar) else {
        println!("SONUÇ: kullanılabilir kontrol dosyası YOK.");
        return 2;
    };
    println!("Seçilen: {}", kontrol.yol.display());
    if !dene {
        println!("Gerçek deneme için: redmi-sunucu pil-test --dene");
        return 0;
    }
    println!("Şarj kesiliyor, 10 sn bekleniyor...");
    if let Err(e) = kontrol.sarj_ayarla(false) {
        println!("SONUÇ: yazılamadı: {e}");
        return 3;
    }
    std::thread::sleep(std::time::Duration::from_secs(10));
    let kesik = oku_pil(&ayar.sysfs_kok).durum;
    let geri = kontrol.sarj_ayarla(true);
    std::thread::sleep(std::time::Duration::from_secs(5));
    let acik = oku_pil(&ayar.sysfs_kok).durum;
    println!("Kesikken durum: {kesik:?}  Geri açınca: {acik:?}  Geri açma: {geri:?}");
    let calisti = matches!(kesik.as_deref(), Some("Discharging") | Some("Not charging"));
    println!(
        "SONUÇ: {}",
        if calisti { "ÇALIŞIYOR" } else { "ÇALIŞMIYOR GİBİ (şarj aleti takılı mı?)" }
    );
    if calisti { 0 } else { 4 }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn ayar(kok: &Path) -> PilAyar {
        PilAyar {
            sysfs_kok: kok.to_path_buf(),
            ..Default::default()
        }
    }

    #[test]
    fn karar_mantigi() {
        let a = PilAyar::default(); // 40-80, 45 °C
        assert!(!karar(&a, 85, Some(30.0), true, false).0);
        assert!(!karar(&a, 80, Some(30.0), true, false).0);
        assert!(karar(&a, 40, Some(30.0), false, false).0);
        assert!(karar(&a, 60, Some(30.0), true, false).0);
        assert!(!karar(&a, 60, Some(30.0), false, false).0);
        // Sıcak: kes
        let (izin, sicak, _) = karar(&a, 30, Some(46.0), true, false);
        assert!(!izin && sicak);
        // Hâlâ ılık: bekle
        let (izin, sicak, _) = karar(&a, 30, Some(43.0), false, true);
        assert!(!izin && sicak);
        // Soğudu: aç
        let (izin, sicak, _) = karar(&a, 60, Some(40.0), false, true);
        assert!(izin && !sicak);
        // Sıcaklık okunamıyorsa yüzdeye göre
        assert!(karar(&a, 30, None, false, false).0);
    }

    #[test]
    fn sahte_sysfs_okuma_ve_yazma() {
        let d = tempfile::tempdir().unwrap();
        let b = d.path().join("battery");
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(b.join("capacity"), "77\n").unwrap();
        std::fs::write(b.join("temp"), "312\n").unwrap();
        std::fs::write(b.join("status"), "Charging\n").unwrap();
        std::fs::write(b.join("charging_enabled"), "1\n").unwrap();
        let a = ayar(d.path());
        let p = oku_pil(d.path());
        assert_eq!(p.yuzde, Some(77));
        assert!((p.sicaklik.unwrap() - 31.2).abs() < 0.01);
        let k = kontrol_bul(&a).expect("kontrol bulunmalı");
        assert!(k.yol.ends_with("charging_enabled"));
        assert_eq!(k.mevcut(), Some(true));
        k.sarj_ayarla(false).unwrap();
        assert_eq!(k.mevcut(), Some(false));
    }

    #[test]
    fn kablo_okuma() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(oku_pil(d.path()).kablo, None);
        std::fs::create_dir_all(d.path().join("usb")).unwrap();
        std::fs::write(d.path().join("usb/present"), "1\n").unwrap();
        std::fs::write(d.path().join("usb/online"), "0\n").unwrap();
        std::fs::write(d.path().join("usb/real_type"), "USB\n").unwrap();
        let p = oku_pil(d.path());
        assert_eq!(p.kablo, Some(true));
        assert_eq!(p.kaynak.as_deref(), Some("USB"));
        std::fs::write(d.path().join("usb/present"), "0\n").unwrap();
        assert_eq!(oku_pil(d.path()).kablo, Some(false));
    }

    #[test]
    fn sarj_uyarilari() {
        let mut h = UyariHafiza::default();
        // Açılış: takılı, uyarı yok
        assert!(uyari_adimi(&mut h, Some(true), Some(70), Some("USB_DCP")).is_empty());
        assert!(uyari_adimi(&mut h, Some(true), Some(70), Some("USB_DCP")).is_empty());
        // Tek okumalık kopma: süzülür
        assert!(uyari_adimi(&mut h, Some(false), Some(70), None).is_empty());
        assert!(uyari_adimi(&mut h, Some(true), Some(70), Some("USB_DCP")).is_empty());
        // Gerçek çıkarma: iki okuma
        assert!(uyari_adimi(&mut h, Some(false), Some(69), None).is_empty());
        let m = uyari_adimi(&mut h, Some(false), Some(69), None);
        assert_eq!(m.len(), 1);
        assert!(m[0].contains("çıkarıldı") && m[0].contains("%69"));
        assert!(uyari_adimi(&mut h, Some(false), Some(69), None).is_empty());
        // Düşük pil: %20'de bir, %10'da bir kez
        assert!(uyari_adimi(&mut h, Some(false), Some(20), None)[0].contains("takılı değil"));
        assert!(uyari_adimi(&mut h, Some(false), Some(15), None).is_empty());
        assert_eq!(uyari_adimi(&mut h, Some(false), Some(10), None).len(), 1);
        assert!(uyari_adimi(&mut h, Some(false), Some(5), None).is_empty());
        // Bilgisayar portuna takıldı: not ekli
        uyari_adimi(&mut h, Some(true), Some(5), Some("USB"));
        let m = uyari_adimi(&mut h, Some(true), Some(6), Some("USB"));
        assert!(m[0].contains("takıldı") && m[0].contains("bilgisayar"));
        // Doldu, sonra takılıyken yine düştü: uyarı yeniden gelir ve şarj aletini suçlar
        assert!(uyari_adimi(&mut h, Some(true), Some(35), Some("USB")).is_empty());
        let m = uyari_adimi(&mut h, Some(true), Some(19), Some("USB"));
        assert!(m[0].contains("karşılamıyor"));
        // Kablo bilgisi hiç yoksa yalnız düşük pil
        let mut h2 = UyariHafiza::default();
        assert_eq!(uyari_adimi(&mut h2, None, Some(9), None).len(), 1);
    }

    #[test]
    fn oncelik_input_suspend() {
        let d = tempfile::tempdir().unwrap();
        let b = d.path().join("battery");
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(b.join("charging_enabled"), "1").unwrap();
        std::fs::write(b.join("input_suspend"), "0").unwrap();
        let k = kontrol_bul(&ayar(d.path())).unwrap();
        assert!(k.yol.ends_with("input_suspend"));
        assert_eq!(k.kapali, "1");
    }

    #[test]
    fn elle_kontrol_dosyasi() {
        let d = tempfile::tempdir().unwrap();
        let ozel = d.path().join("ozel_dosya");
        std::fs::write(&ozel, "Y").unwrap();
        let mut a = ayar(d.path());
        a.kontrol_dosyasi = Some(format!("{}:Y:N", ozel.display()));
        let k = kontrol_bul(&a).unwrap();
        assert_eq!(k.acik, "Y");
        assert_eq!(k.mevcut(), Some(true));
    }

    #[tokio::test]
    async fn dongu_kapanista_sarji_acar() {
        let d = tempfile::tempdir().unwrap();
        let b = d.path().join("battery");
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(b.join("capacity"), "90").unwrap();
        std::fs::write(b.join("temp"), "300").unwrap();
        std::fs::write(b.join("charging_enabled"), "1").unwrap();
        let mut a = ayar(d.path());
        a.aralik_sn = 1;
        let durum: PaylasilanPil = Default::default();
        let (tx, rx) = tokio::sync::watch::channel(false);
        let is = tokio::spawn(dongu(a, AkimAyari::yukle(d.path()), durum.clone(), rx));
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        // %90 > %80 → şarj kesilmiş olmalı
        assert_eq!(std::fs::read_to_string(b.join("charging_enabled")).unwrap(), "0");
        assert!(!durum.lock().unwrap().sarj_izni);
        tx.send(true).unwrap();
        is.await.unwrap();
        assert_eq!(std::fs::read_to_string(b.join("charging_enabled")).unwrap(), "1");
    }

    #[tokio::test]
    async fn bosta_kipi_gerilimi_sabitler() {
        let d = tempfile::tempdir().unwrap();
        let b = d.path().join("battery");
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(b.join("capacity"), "85").unwrap();
        std::fs::write(b.join("temp"), "300").unwrap();
        std::fs::write(b.join("voltage_now"), "4012345").unwrap();
        std::fs::write(b.join("input_suspend"), "0").unwrap();
        // Önceki çalışmadan düşük değer kalmış; özgün değer kayıtta.
        std::fs::write(b.join("voltage_max"), "3900000").unwrap();
        std::fs::write(d.path().join("pil-ozgun-gerilim.txt"), "4470000").unwrap();
        let mut a = ayar(d.path());
        a.aralik_sn = 1;
        let durum: PaylasilanPil = Default::default();
        let (tx, rx) = tokio::sync::watch::channel(false);
        let is = tokio::spawn(dongu(a.clone(), AkimAyari::yukle(d.path()), durum.clone(), rx));
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        // %85 > %80: giriş açık kalır, gerilim o anki gerilime iner.
        assert_eq!(std::fs::read_to_string(b.join("input_suspend")).unwrap(), "0");
        assert_eq!(std::fs::read_to_string(b.join("voltage_max")).unwrap(), "4010000");
        {
            let p = durum.lock().unwrap();
            assert!(p.bosta && !p.sarj_izni && p.bosta_mv == Some(4010));
        }
        // Pil boştayken 3 puan artarsa (%88) boşta işe yaramıyor sayılır: giriş kesilir, gerilim geri gelir.
        std::fs::write(b.join("capacity"), "88").unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(1300)).await;
        assert_eq!(std::fs::read_to_string(b.join("input_suspend")).unwrap(), "1");
        assert_eq!(std::fs::read_to_string(b.join("voltage_max")).unwrap(), "4470000");
        assert!(!durum.lock().unwrap().bosta);
        tx.send(true).unwrap();
        is.await.unwrap();
        assert_eq!(std::fs::read_to_string(b.join("input_suspend")).unwrap(), "0");
        assert_eq!(std::fs::read_to_string(b.join("voltage_max")).unwrap(), "4470000");

        // Sıcaklıkta boşta değil, giriş kesilir. Boşta kapalıysa eski yöntem.
        std::fs::write(b.join("capacity"), "85").unwrap();
        std::fs::write(b.join("temp"), "470").unwrap();
        let (tx, rx) = tokio::sync::watch::channel(false);
        let durum: PaylasilanPil = Default::default();
        let is = tokio::spawn(dongu(a.clone(), AkimAyari::yukle(d.path()), durum.clone(), rx));
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert_eq!(std::fs::read_to_string(b.join("input_suspend")).unwrap(), "1");
        assert_eq!(std::fs::read_to_string(b.join("voltage_max")).unwrap(), "4470000");
        tx.send(true).unwrap();
        is.await.unwrap();
        std::fs::write(b.join("temp"), "300").unwrap();
        a.bosta_kipi = false;
        let (tx, rx) = tokio::sync::watch::channel(false);
        let is = tokio::spawn(dongu(a, AkimAyari::yukle(d.path()), durum.clone(), rx));
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert_eq!(std::fs::read_to_string(b.join("input_suspend")).unwrap(), "1");
        assert!(!durum.lock().unwrap().bosta);
        tx.send(true).unwrap();
        is.await.unwrap();
    }

    #[test]
    fn bosta_hedef_sinirlari() {
        assert_eq!(bosta_hedefi(4_012_345, 4_470_000), 4_010_000);
        assert_eq!(bosta_hedefi(0, 4_470_000), 3_600_000);
        assert_eq!(bosta_hedefi(4_500_000, 4_470_000), 4_350_000);
        assert_eq!(bosta_hedefi(4_300_000, 4_200_000), 4_200_000);
    }

    #[test]
    fn joker_ve_yol_acma() {
        assert!(joker_eslesir("*charging_enable*", "battery_charging_enabled"));
        assert!(joker_eslesir("pm?_charger", "pm8_charger"));
        assert!(!joker_eslesir("*disable_charg*", "input_suspend"));
        let d = tempfile::tempdir().unwrap();
        for k in ["battery", "usb", "main"] {
            std::fs::create_dir_all(d.path().join(k)).unwrap();
        }
        std::fs::write(d.path().join("usb/input_suspend"), "0").unwrap();
        std::fs::write(d.path().join("battery/input_suspend"), "0").unwrap();
        let l = yol_ac(d.path(), "*/input_suspend");
        assert_eq!(l, vec![d.path().join("battery/input_suspend"), d.path().join("usb/input_suspend")]);
        assert!(yol_ac(d.path(), "*/yok").is_empty());
        // ACC deseni: yalnız usb altında olan da bulunur
        std::fs::remove_file(d.path().join("battery/input_suspend")).unwrap();
        let k = kontrol_bul(&ayar(d.path())).unwrap();
        assert_eq!(k.yol, d.path().join("usb/input_suspend"));
        assert_eq!((k.acik.as_str(), k.kapali.as_str()), ("0", "1"));
    }

    #[test]
    fn akim_dosyasi_ve_karar() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("main")).unwrap();
        std::fs::write(d.path().join("main/force_main_fcc"), "4800000\n").unwrap();
        let a = akim_bul(d.path()).unwrap();
        assert_eq!(a.ozgun, 4_800_000);
        assert_eq!(a.oku(), Some(4_800_000));
        assert_eq!(akim_karari(0, 4_800_000, Some(4_800_000), false), None);
        assert_eq!(akim_karari(1000, 4_800_000, Some(4_800_000), false), Some(1_000_000));
        assert_eq!(akim_karari(1000, 4_800_000, Some(1_000_000), true), None);
        assert_eq!(akim_karari(1000, 4_800_000, Some(4_800_000), true), Some(1_000_000));
        assert_eq!(akim_karari(9000, 4_800_000, Some(4_800_000), false), None);
        assert_eq!(akim_karari(0, 4_800_000, Some(1_000_000), true), Some(4_800_000));
        let s = AkimAyari::yukle(d.path());
        assert_eq!(s.al(), 0);
        s.ayarla(1500).unwrap();
        assert!(s.ayarla(50).is_err());
        assert_eq!(AkimAyari::yukle(d.path()).al(), 1500);
    }
}
