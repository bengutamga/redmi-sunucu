//! Telegram botu: gruba atılan linki telefon indirir, bot dosyayı aynı gruba yükler,
//! telefondaki kopya silinir. Panelden de telefondaki ya da bilgisayardan seçilen bir
//! dosya istenen gruba gönderilebilir.
//!
//! Standart Bot API en çok 50 MB yüklemeye izin verdiği için Telegram'ın resmi yerel
//! Bot API sunucusu (telegram-bot-api, modülle gelir) telefonda 127.0.0.1'de çalıştırılır.
//! Bu kipte sınır 2 GB'tır ve dosya kopyalanmadan `file://` yoluyla yüklenir.
//!
//! Güvenlik: bota özelden ilk yazan kişi sahip olur. Bot yalnız sahibinin komutlarını
//! dinler; sahibinin eklemediği gruplardan kendiliğinden çıkar.

use crate::indirme::Indirici;
use crate::pil::PaylasilanPil;
use crate::tailscale::PaylasilanUzak;
use crate::video::Video;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::process::Command;
use tokio::sync::{Notify, Semaphore};

/// Yerel Bot API sunucusunda yüklenebilecek en büyük dosya.
pub const EN_BUYUK: u64 = 2000 * 1024 * 1024;
/// Bundan büyük dosyalar bu boyutta parçalara (ad.001, ad.002 …) bölünerek gönderilir.
/// 7-Zip ".001" dosyasını açınca parçaları birleştirir.
const PARCA: u64 = 1900 * 1024 * 1024;
/// Parçalanarak gönderilebilecek en büyük dosya.
pub const BOLME_SINIRI: u64 = 100 * 1024 * 1024 * 1024;

/// Parça boyutu; testler RS_TG_PARCA ile küçültür (o zaman tek parça sınırı da odur).
fn parca_boyutu() -> Option<u64> {
    std::env::var("RS_TG_PARCA").ok().and_then(|s| s.parse::<u64>().ok()).filter(|b| *b > 0)
}

/// Tek parça gönderilebilecek en büyük dosya.
pub fn tek_parca_siniri() -> u64 {
    parca_boyutu().unwrap_or(EN_BUYUK)
}

/// (başlangıç, uzunluk) parçaları.
pub fn parca_plani(boyut: u64, parca: u64) -> Vec<(u64, u64)> {
    (0..boyut.div_ceil(parca.max(1))).map(|i| (i * parca, parca.min(boyut - i * parca))).collect()
}

/// Büyük olduğunda oynatılabilir bölümlere ayrılabilen video uzantıları.
pub fn bolunebilir_video(dosya: &Path) -> bool {
    let uzanti = dosya.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(uzanti.as_str(), "mp4" | "m4v" | "mov" | "mkv" | "webm" | "ts" | "avi" | "flv")
}

/// Bölüm süresi (saniye): her bölüm sınırın yaklaşık `oran`ı kadar olsun.
pub fn bolum_suresi(sure: u64, boyut: u64, sinir: u64, oran: f64) -> f64 {
    let adet = (boyut as f64 / (sinir as f64 * oran)).ceil().max(2.0);
    (sure.max(1) as f64 / adet).max(1.0)
}

/// `ffmpeg -i` çıktısındaki seslerin hepsi Telegram'ın oynattığı türlerden mi (AAC, MP3)?
pub fn ses_uyumlu(ffmpeg_cikti: &str) -> bool {
    ffmpeg_cikti
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix("Stream #").and_then(|s| s.split_once("Audio: ")))
        .all(|(_, tur)| tur.starts_with("aac") || tur.starts_with("mp3"))
}

/// "film.mkv" → "film.mkv.001" (1000'den çok parçada hane sayısı artar).
pub fn parca_adi(ad: &str, sira: usize, adet: usize) -> String {
    let hane = adet.to_string().len().max(3);
    format!("{ad}.{:0hane$}", sira + 1)
}
const RESOLV: &str = "/dev/resolv.conf";
const BULUT: &str = "https://api.telegram.org";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TgAyar {
    pub aktif: bool,
    pub bot_anahtari: String,
    pub api_id: String,
    pub api_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Grup {
    pub id: i64,
    pub ad: String,
    pub tur: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Kayit {
    sahip: Option<i64>,
    sahip_ad: String,
    gruplar: Vec<Grup>,
    /// Bulut Bot API'den çıkış yapılan botun kimliği (anahtarın ilk kısmı).
    bulut_cikis: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct TgDurum {
    /// kapali | eksik | baslatiliyor | bagli | hata
    pub durum: String,
    pub aciklama: String,
    pub bot_adi: Option<String>,
    pub kullanici_adi: Option<String>,
    /// Grupta düz mesajları görebiliyor mu (BotFather /setprivacy).
    pub grup_mesajlari: Option<bool>,
    pub program_var: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TgIs {
    pub id: String,
    pub ad: String,
    pub sohbet: String,
    /// inceleniyor | secim | sirada | indiriliyor | yukleniyor | bitti | hata | iptal
    pub durum: String,
    pub asama: String,
    pub inen: u64,
    pub toplam: u64,
    pub hata: Option<String>,
}

/// Kalite seçimi bekleyen video linki.
struct Bekleyen {
    is_id: String,
    anahtar: String,
    sohbet: i64,
    durum_mesaj: i64,
    yanit: i64,
    baslik: String,
    zaman: Instant,
}

/// Süren bir işi durdurmak için.
#[derive(Clone)]
enum Kaynak {
    Video(String),
    Aria(String),
    Oto(Arc<Notify>),
}

#[derive(Clone)]
pub struct Telegram {
    pub durum: Arc<Mutex<TgDurum>>,
    ayar: Arc<Mutex<TgAyar>>,
    kayit: Arc<Mutex<Kayit>>,
    isler: Arc<Mutex<Vec<TgIs>>>,
    bekleyen: Arc<Mutex<HashMap<String, Bekleyen>>>,
    kaynaklar: Arc<Mutex<HashMap<String, Kaynak>>>,
    iptal_edilen: Arc<Mutex<Vec<String>>>,
    yeniden: Arc<Notify>,
    yukleme_sira: Arc<Semaphore>,
    klasor: PathBuf,
    prog: PathBuf,
    port: u16,
    dns: Vec<String>,
    kok: PathBuf,
    video: Video,
    indirici: Indirici,
    pil: PaylasilanPil,
    uzak: PaylasilanUzak,
}

fn kilit<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn json_oku<T: for<'a> Deserialize<'a> + Default>(yol: &Path) -> T {
    std::fs::read_to_string(yol).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn json_yaz<T: Serialize>(yol: &Path, deger: &T) {
    let gecici = yol.with_extension("yeni");
    let metin = serde_json::to_string_pretty(deger).unwrap_or_default();
    if std::fs::write(&gecici, metin).and_then(|_| std::fs::rename(&gecici, yol)).is_err() {
        uyari!("Telegram: {} yazılamadı", yol.display());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(yol, std::fs::Permissions::from_mode(0o600));
    }
}

fn yeni_id(on: &str) -> String {
    format!("{on}{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))
}

/// Bot anahtarının ilk kısmı (bot kimliği); günlüğe ve panele sadece bu yazılır.
fn bot_kimligi(anahtar: &str) -> String {
    anahtar.split(':').next().unwrap_or("").to_string()
}

pub fn anahtar_gecerli(a: &str) -> bool {
    let mut p = a.splitn(2, ':');
    let (Some(id), Some(gizli)) = (p.next(), p.next()) else { return false };
    !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && gizli.len() >= 30
        && gizli.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Mesajdaki linkler (http/https/ftp/magnet), en çok 5 tane.
pub fn linkleri_bul(metin: &str) -> Vec<String> {
    let mut l = Vec::new();
    for kelime in metin.split(|c: char| c.is_whitespace() || c == '<' || c == '>' || c == '"') {
        let k = kelime.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | '\'' | '«' | '»'));
        let kucuk = k.to_ascii_lowercase();
        let uygun = ["http://", "https://", "ftp://", "magnet:?"].iter().any(|o| kucuk.starts_with(o));
        if uygun && crate::indirme::link_gecerli(k) && !l.iter().any(|x| x == k) {
            l.push(k.to_string());
        }
        if l.len() == 5 {
            break;
        }
    }
    l
}

/// Link aria2 ile mi (doğrudan dosya, torrent, magnet) yoksa yt-dlp ile mi indirilecek?
pub fn dogrudan_dosya_mi(link: &str) -> bool {
    let k = link.to_ascii_lowercase();
    if k.starts_with("magnet:") || k.starts_with("ftp://") {
        return true;
    }
    let yol = k.split(['?', '#']).next().unwrap_or("");
    let uzanti = yol.rsplit('/').next().and_then(|s| s.rsplit_once('.')).map(|(_, u)| u).unwrap_or("");
    const DOSYA: &[&str] = &[
        "torrent", "zip", "rar", "7z", "tar", "gz", "xz", "bz2", "zst", "iso", "img", "apk", "exe", "msi", "dmg", "deb",
        "pdf", "epub", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "csv", "json", "mkv", "avi", "mov", "wmv",
        "flv", "mp3", "flac", "wav", "ogg", "opus", "aac", "m4a", "jpg", "jpeg", "png", "gif", "webp", "bmp", "heic",
        "srt", "ass", "bin",
    ];
    // mp4/webm gibi video uzantıları da doğrudan dosya olabilir ama site sayfası olmadığı için aria2 daha hızlı.
    DOSYA.contains(&uzanti) || matches!(uzanti, "mp4" | "webm" | "m4v")
}

/// cookies.txt (Netscape biçimi) geçerli mi? Çerez sayısı ve site adları döner.
pub fn cerez_dosyasi_ozet(metin: &str) -> Result<(usize, Vec<String>), String> {
    let mut adet = 0;
    let mut siteler: Vec<String> = Vec::new();
    for satir in metin.lines() {
        let s = satir.strip_prefix("#HttpOnly_").unwrap_or(satir);
        if s.starts_with('#') || s.trim().is_empty() {
            continue;
        }
        let alan: Vec<&str> = s.split('\t').collect();
        if alan.len() < 7 {
            continue;
        }
        adet += 1;
        let site = alan[0].trim_start_matches('.').to_string();
        // Kısa göster: instagram.com, tiktok.com …
        let kok = site.rsplitn(3, '.').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(".");
        if !siteler.contains(&kok) {
            siteler.push(kok);
        }
    }
    if adet == 0 {
        return Err(t!("Bu bir cookies.txt dosyası değil (Netscape biçiminde çerez bulunamadı). Tarayıcıdaki \"Get cookies.txt LOCALLY\" eklentisiyle dışa aktar.", "This is not a cookies.txt file (no Netscape-format cookies found). Export it with the \"Get cookies.txt LOCALLY\" browser extension.").into());
    }
    siteler.sort();
    siteler.truncate(8);
    Ok((adet, siteler))
}

/// file:// yolu için yüzde kodlama (Bot API sunucusu yolu çözüyor).
fn dosya_uri(yol: &Path) -> String {
    let mut s = String::from("file://");
    for b in yol.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

pub fn boyut_yaz(b: u64) -> String {
    let b = b as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} GB", b / 1024.0 / 1024.0 / 1024.0)
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0)
    } else if b >= 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{b:.0} B")
    }
}

fn ilerleme_cubugu(inen: u64, toplam: u64) -> String {
    if toplam == 0 {
        return boyut_yaz(inen);
    }
    let oran = (inen as f64 / toplam as f64).clamp(0.0, 1.0);
    let dolu = (oran * 10.0).round() as usize;
    format!("{}{} %{:.0} · {} / {}", "▰".repeat(dolu), "▱".repeat(10 - dolu), oran * 100.0, boyut_yaz(inen), boyut_yaz(toplam))
}

/// HTML kipinde güvenli metin.
fn kacis(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn kisalt(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

/// ffmpeg çıktısından süre (sn), genişlik, yükseklik.
pub fn medya_bilgisi(ffmpeg_cikti: &str) -> (Option<u64>, Option<u32>, Option<u32>) {
    let mut sure = None;
    let mut boyut = None;
    for satir in ffmpeg_cikti.lines() {
        let s = satir.trim();
        if sure.is_none() {
            if let Some(d) = s.strip_prefix("Duration: ") {
                let z = d.split(',').next().unwrap_or("");
                let p: Vec<f64> = z.split(':').filter_map(|x| x.trim().parse().ok()).collect();
                if p.len() == 3 {
                    sure = Some((p[0] * 3600.0 + p[1] * 60.0 + p[2]).round() as u64);
                }
            }
        }
        if boyut.is_none() && s.contains("Video:") {
            for parca in s.split([',', ' ']) {
                if let Some((g, y)) = parca.split_once('x') {
                    if let (Ok(g), Ok(y)) = (g.parse::<u32>(), y.parse::<u32>()) {
                        if g > 0 && y > 0 {
                            boyut = Some((g, y));
                            break;
                        }
                    }
                }
            }
        }
    }
    (sure, boyut.map(|b| b.0), boyut.map(|b| b.1))
}

/// Bot API çağrısı (bloklayan). 429'da bekleyip tekrar dener.
fn api_engelli(taban: &str, anahtar: &str, yontem: &str, govde: &Value, sure: Duration) -> Result<Value, String> {
    let ajan: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(sure))
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .into();
    for _ in 0..4 {
        let mut y = ajan
            .post(&format!("{taban}/bot{anahtar}/{yontem}"))
            .header("Content-Type", "application/json")
            .send(govde.to_string())
            .map_err(|e| tf!("Telegram'a ulaşılamadı: {}", "Could not reach Telegram: {}", e.to_string().replace(anahtar, "***")))?;
        let metin = y
            .body_mut()
            .with_config()
            .limit(32 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| tf!("Telegram yanıtı okunamadı: {e}", "Could not read Telegram's reply: {e}"))?;
        let v: Value = serde_json::from_str(&metin).map_err(|_| tf!("Telegram yanıtı anlaşılamadı: {}", "Could not understand Telegram's reply: {}", kisalt(&metin, 200)))?;
        if v.get("ok").and_then(|o| o.as_bool()) == Some(true) {
            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
        }
        if let Some(bekle) = v.pointer("/parameters/retry_after").and_then(|r| r.as_u64()) {
            std::thread::sleep(Duration::from_secs(bekle.min(60) + 1));
            continue;
        }
        let kod = v.get("error_code").and_then(|c| c.as_i64()).unwrap_or(0);
        let aciklama = v.get("description").and_then(|d| d.as_str()).unwrap_or(t!("bilinmeyen hata", "unknown error"));
        return Err(format!("{kod}: {aciklama}"));
    }
    Err(t!("Telegram çok fazla istek dedi, sonra tekrar dene", "Telegram says too many requests, try again later").into())
}

fn yardim_metni(grup_mesajlari: Option<bool>) -> String {
    let mut s = String::from(
        t!("<b>Redmi Sunucu botu</b>\n\
         Beni bir gruba ekle, gruba link at: telefon indirir, ben dosyayı o gruba yüklerim, telefondaki kopya silinir.\n\n\
         • Instagram, TikTok, X, Facebook, YouTube Shorts: sormadan indirip yüklerim (fotoğraf ve albüm de).\n\
         • YouTube, ok.ru gibi uzun videolarda kalite seçtiririm.\n\
         • Doğrudan dosya ve IDM'den kopyalanan akış linki, torrent ve magnet de olur.\n\
         • Instagram fotoğrafları giriş ister: tarayıcından aldığın cookies.txt dosyasını bana özelden gönder.\n\
         • 2 GB'tan büyük videolar, her biri Telegram'da oynayan bölümler halinde gelir.\n\
         • 2 GB'tan büyük diğer dosyalar parça parça (.001, .002…) gelir; hepsini indirip 7-Zip ile .001'i açınca birleşir.\n\n\
         /durum – telefonun durumu\n/isler – süren işler\n/cerezsil – kayıtlı çerezleri sil\n/yardim – bu mesaj", "<b>Redmi Sunucu bot</b>\nAdd me to a group and post a link there: the phone downloads it, I upload the file to that group, and the copy on the phone is deleted.\n\n• Instagram, TikTok, X, Facebook, YouTube Shorts: I download and upload without asking (photos and albums too).\n• For long videos (YouTube, ok.ru…) I let you pick the quality.\n• Direct file links, stream links copied from IDM, torrents and magnets also work.\n• Instagram photos need a login: send me the cookies.txt file from your browser in a private chat.\n• Videos over 2 GB arrive as several videos that each play in Telegram.\n• Other files over 2 GB arrive in parts (.001, .002…); download them all and open .001 with 7-Zip to join them.\n\n/status – phone status\n/jobs – running jobs\n/clearcookies – delete saved cookies\n/help – this message"),
    );
    if grup_mesajlari == Some(false) {
        s.push_str(
            t!("\n\n⚠️ Gruplarda düz mesajları görebilmem için @BotFather'da /setprivacy → botu seç → <b>Disable</b> yap \
             (ya da beni grupta yönetici yap). Sonra beni gruptan çıkarıp yeniden ekle.", "\n\n⚠️ To see plain messages in groups, go to @BotFather → /setprivacy → choose the bot → <b>Disable</b> (or make me a group admin). Then remove me from the group and add me again."),
        );
    }
    s
}

impl Telegram {
    #[allow(clippy::too_many_arguments)]
    pub fn yeni(
        veri_klasoru: &Path,
        program_klasoru: Option<PathBuf>,
        dns: Vec<String>,
        kok: &Path,
        video: Video,
        indirici: Indirici,
        pil: PaylasilanPil,
        uzak: PaylasilanUzak,
    ) -> Self {
        let klasor = veri_klasoru.join("telegram");
        let _ = std::fs::create_dir_all(&klasor);
        let prog = program_klasoru
            .or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("telegram-bot-api");
        let ayar: TgAyar = json_oku(&klasor.join("ayar.json"));
        let kayit: Kayit = json_oku(&klasor.join("kayit.json"));
        Telegram {
            durum: Arc::new(Mutex::new(TgDurum { durum: "kapali".into(), program_var: prog.is_file(), ..Default::default() })),
            ayar: Arc::new(Mutex::new(ayar)),
            kayit: Arc::new(Mutex::new(kayit)),
            isler: Default::default(),
            bekleyen: Default::default(),
            kaynaklar: Default::default(),
            iptal_edilen: Default::default(),
            yeniden: Arc::new(Notify::new()),
            yukleme_sira: Arc::new(Semaphore::new(1)),
            klasor,
            prog,
            // Deneme kopyası asıl botla aynı telefonda çalışabilsin diye değiştirilebilir.
            port: std::env::var("RS_TG_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8081),
            dns,
            kok: kok.to_path_buf(),
            video,
            indirici,
            pil,
            uzak,
        }
    }

    fn durum_ayarla(&self, durum: &str, aciklama: impl Into<String>) {
        let mut d = kilit(&self.durum);
        d.durum = durum.into();
        d.aciklama = aciklama.into();
    }

    fn anahtar(&self) -> String {
        kilit(&self.ayar).bot_anahtari.clone()
    }

    fn kayit_kaydet(&self) {
        let k = kilit(&self.kayit).clone();
        json_yaz(&self.klasor.join("kayit.json"), &k);
    }

    fn bagli(&self) -> bool {
        kilit(&self.durum).durum == "bagli"
    }

    // ---------- Panel için ----------

    /// Panelde gösterilecek bilgiler (gizli değerler maskeli).
    pub fn panel_bilgisi(&self) -> Value {
        let a = kilit(&self.ayar).clone();
        let k = kilit(&self.kayit).clone();
        let maske = |s: &str| if s.is_empty() { String::new() } else { format!("{}••••", s.chars().take(4).collect::<String>()) };
        json!({
            "durum": kilit(&self.durum).clone(),
            "ayar": {
                "aktif": a.aktif,
                "bot_anahtari": if a.bot_anahtari.is_empty() { String::new() } else { format!("{}:••••", bot_kimligi(&a.bot_anahtari)) },
                "api_id": a.api_id,
                "api_hash": maske(&a.api_hash),
            },
            "sahip": k.sahip.map(|_| k.sahip_ad.clone()),
            "sahip_id": k.sahip,
            "gruplar": k.gruplar,
            "isler": kilit(&self.isler).clone(),
        })
    }

    /// Panelden ayar değişikliği. Boş bırakılan gizli alanlar eskisi gibi kalır.
    pub fn ayar_degistir(&self, aktif: bool, bot_anahtari: &str, api_id: &str, api_hash: &str) -> Result<(), String> {
        let mut a = kilit(&self.ayar).clone();
        let (bot_anahtari, api_id, api_hash) = (bot_anahtari.trim(), api_id.trim(), api_hash.trim());
        if !bot_anahtari.is_empty() && !bot_anahtari.contains('•') {
            if !anahtar_gecerli(bot_anahtari) {
                return Err(t!("Bot anahtarı hatalı görünüyor. @BotFather'ın verdiği 123456:ABC... biçimindeki metnin tamamını yapıştır.", "The bot token looks wrong. Paste the whole 123456:ABC... text that @BotFather gave you.").into());
            }
            if bot_kimligi(bot_anahtari) != bot_kimligi(&a.bot_anahtari) {
                // Başka bot: eski sahip ve gruplar geçersiz.
                *kilit(&self.kayit) = Kayit::default();
                self.kayit_kaydet();
            }
            a.bot_anahtari = bot_anahtari.to_string();
        }
        if !api_id.is_empty() {
            if !api_id.chars().all(|c| c.is_ascii_digit()) || api_id.len() > 12 {
                return Err(t!("api_id yalnız rakamlardan oluşur.", "api_id contains only digits.").into());
            }
            a.api_id = api_id.to_string();
        }
        if !api_hash.is_empty() && !api_hash.contains('•') {
            if api_hash.len() != 32 || !api_hash.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(t!("api_hash 32 karakterlik (0-9, a-f) bir metindir.", "api_hash is a 32-character text (0-9, a-f).").into());
            }
            a.api_hash = api_hash.to_lowercase();
        }
        a.aktif = aktif;
        if aktif && (a.bot_anahtari.is_empty() || a.api_id.is_empty() || a.api_hash.is_empty()) {
            return Err(t!("Açmak için bot anahtarı, api_id ve api_hash üçü de gerekli.", "The bot token, api_id and api_hash are all needed to turn it on.").into());
        }
        json_yaz(&self.klasor.join("ayar.json"), &a);
        *kilit(&self.ayar) = a;
        bilgi!("Telegram ayarları değişti (açık: {aktif}).");
        self.yeniden.notify_one();
        Ok(())
    }

    pub fn sahip_sifirla(&self) {
        let mut k = kilit(&self.kayit);
        k.sahip = None;
        k.sahip_ad.clear();
        drop(k);
        self.kayit_kaydet();
        bilgi!("Telegram: bot sahibi sıfırlandı; bota özelden ilk yazan yeni sahip olur.");
    }

    /// Botu bir gruptan çıkarır.
    pub async fn gruptan_cik(&self, id: i64) -> Result<(), String> {
        let sonuc = self.api("leaveChat", json!({ "chat_id": id })).await;
        kilit(&self.kayit).gruplar.retain(|g| g.id != id);
        self.kayit_kaydet();
        sonuc.map(|_| ())
    }

    /// Telefondaki bir dosyayı gruba gönderir. `sil`: yüklendikten sonra silinsin mi.
    pub fn dosya_gonder(&self, sohbet: i64, yol: PathBuf, sil: bool) -> Result<String, String> {
        if !self.bagli() {
            return Err(t!("Telegram botu bağlı değil.", "The Telegram bot is not connected.").into());
        }
        let grup = kilit(&self.kayit).gruplar.iter().find(|g| g.id == sohbet).cloned();
        let sahip = kilit(&self.kayit).sahip;
        let sohbet_adi = match grup {
            Some(g) => g.ad,
            None if sahip == Some(sohbet) => t!("Özel sohbet", "Private chat").into(),
            None => return Err(t!("Bu grup botun listesinde yok.", "This group is not in the bot's list.").into()),
        };
        let boyut = std::fs::metadata(&yol).map_err(|e| tf!("dosya okunamadı: {e}", "could not read the file: {e}"))?.len();
        if boyut > BOLME_SINIRI {
            return Err(tf!("Dosya {}; en çok {} gönderilebilir.", "The file is {}; at most {} can be sent.", boyut_yaz(boyut), boyut_yaz(BOLME_SINIRI)));
        }
        let ad = yol.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        let id = yeni_id("t");
        kilit(&self.isler).push(TgIs {
            id: id.clone(),
            ad: ad.clone(),
            sohbet: sohbet_adi,
            durum: "yukleniyor".into(),
            asama: t!("Sırada", "Queued").into(),
            inen: 0,
            toplam: boyut,
            hata: None,
        });
        let ben = self.clone();
        let id2 = id.clone();
        tokio::spawn(async move {
            ben.is_guncelle(&id2, |x| x.asama = t!("Telegram'a yükleniyor", "Uploading to Telegram").into());
            let sonuc = ben.gonder(&id2, sohbet, None, None, &yol, &ad).await;
            if sil {
                let _ = tokio::fs::remove_file(&yol).await;
                // Panelden gelen dosyanın geçici alt klasörü de gitsin.
                if let Some(ust) = yol.parent() {
                    if ust.starts_with(ben.gecici_klasor()) && ust != ben.gecici_klasor() {
                        let _ = tokio::fs::remove_dir(ust).await;
                    }
                }
            }
            match sonuc {
                Ok(()) => ben.is_bitir(&id2, "bitti", t!("Yüklendi", "Uploaded"), None),
                Err(e) => ben.is_bitir(&id2, "hata", t!("Hata", "Error"), Some(e)),
            }
        });
        Ok(id)
    }

    pub fn gecici_klasor(&self) -> PathBuf {
        self.klasor.join("gonderilecek")
    }

    /// Bitmemiş iş var mı (bakımda yeniden başlatmamak için).
    pub fn suren_is_var(&self) -> bool {
        kilit(&self.isler).iter().any(|x| !matches!(x.durum.as_str(), "bitti" | "hata" | "iptal" | "secim"))
    }

    pub fn isleri_temizle(&self) {
        kilit(&self.isler).retain(|x| !matches!(x.durum.as_str(), "bitti" | "hata" | "iptal"));
    }

    // ---------- İş listesi ----------

    fn is_ekle(&self, ad: &str, sohbet: &str) -> String {
        let id = yeni_id("t");
        let mut l = kilit(&self.isler);
        l.push(TgIs {
            id: id.clone(),
            ad: ad.into(),
            sohbet: sohbet.into(),
            durum: "inceleniyor".into(),
            asama: t!("Link inceleniyor", "Checking the link").into(),
            inen: 0,
            toplam: 0,
            hata: None,
        });
        // Çok eski biten işleri at.
        while l.len() > 40 {
            match l.iter().position(|x| matches!(x.durum.as_str(), "bitti" | "hata" | "iptal")) {
                Some(i) => {
                    l.remove(i);
                }
                None => break,
            }
        }
        id
    }

    fn is_guncelle(&self, id: &str, f: impl FnOnce(&mut TgIs)) {
        if let Some(x) = kilit(&self.isler).iter_mut().find(|x| x.id == id) {
            f(x);
        }
    }

    fn is_bitir(&self, id: &str, durum: &str, asama: &str, hata: Option<String>) {
        self.is_guncelle(id, |x| {
            x.durum = durum.into();
            x.asama = asama.into();
            x.hata = hata;
        });
        kilit(&self.kaynaklar).remove(id);
    }

    fn iptal_mi(&self, id: &str) -> bool {
        kilit(&self.iptal_edilen).iter().any(|x| x == id)
    }

    /// Süren işi durdurur (panelden ya da Telegram'daki düğmeyle).
    pub async fn iptal(&self, id: &str) -> Result<(), String> {
        let durum = kilit(&self.isler).iter().find(|x| x.id == id).map(|x| x.durum.clone()).ok_or(t!("iş bulunamadı", "job not found"))?;
        if matches!(durum.as_str(), "bitti" | "hata" | "iptal") {
            kilit(&self.isler).retain(|x| x.id != id);
            return Ok(());
        }
        kilit(&self.iptal_edilen).push(id.to_string());
        let kaynak = kilit(&self.kaynaklar).get(id).cloned();
        match kaynak {
            Some(Kaynak::Video(v)) => {
                let _ = self.video.iptal(&v);
            }
            Some(Kaynak::Aria(g)) => {
                let _ = self.indirici.iptal(&g).await;
            }
            Some(Kaynak::Oto(n)) => n.notify_one(),
            None => {}
        }
        // Seçim bekleyen bir video ise.
        kilit(&self.bekleyen).retain(|_, b| b.is_id != id);
        if durum == "secim" || durum == "inceleniyor" {
            self.is_bitir(id, "iptal", t!("İptal edildi", "Cancelled"), None);
        }
        Ok(())
    }

    // ---------- Bot API ----------

    async fn api_sureli(&self, yontem: &str, govde: Value, sure: Duration) -> Result<Value, String> {
        let taban = format!("http://127.0.0.1:{}", self.port);
        let anahtar = self.anahtar();
        let yontem = yontem.to_string();
        tokio::task::spawn_blocking(move || api_engelli(&taban, &anahtar, &yontem, &govde, sure))
            .await
            .map_err(|e| e.to_string())?
    }

    async fn api(&self, yontem: &str, govde: Value) -> Result<Value, String> {
        self.api_sureli(yontem, govde, Duration::from_secs(60)).await
    }

    async fn mesaj(&self, sohbet: i64, metin: &str, yanit: Option<i64>, klavye: Option<Value>) -> Option<i64> {
        let mut g = json!({ "chat_id": sohbet, "text": metin, "parse_mode": "HTML", "link_preview_options": { "is_disabled": true } });
        if let Some(y) = yanit {
            g["reply_parameters"] = json!({ "message_id": y, "allow_sending_without_reply": true });
        }
        if let Some(k) = klavye {
            g["reply_markup"] = k;
        }
        match self.api("sendMessage", g).await {
            Ok(v) => v.get("message_id").and_then(|m| m.as_i64()),
            Err(e) => {
                uyari!("Telegram mesajı gönderilemedi: {e}");
                None
            }
        }
    }

    async fn duzenle(&self, sohbet: i64, mesaj: i64, metin: &str, klavye: Option<Value>) {
        let mut g = json!({ "chat_id": sohbet, "message_id": mesaj, "text": metin, "parse_mode": "HTML", "link_preview_options": { "is_disabled": true } });
        g["reply_markup"] = klavye.unwrap_or_else(|| json!({ "inline_keyboard": [] }));
        if let Err(e) = self.api("editMessageText", g).await {
            if !e.contains("not modified") {
                uyari!("Telegram mesajı düzenlenemedi: {e}");
            }
        }
    }

    /// Bot bağlıysa sahibine özelden yazar (metin HTML olarak gider; çağıran kaçış yapmalı).
    pub async fn sahibe_yaz(&self, metin: &str) -> bool {
        if !self.bagli() {
            return false;
        }
        let Some(sahip) = kilit(&self.kayit).sahip else { return false };
        self.mesaj(sahip, metin, None, None).await.is_some()
    }

    async fn mesaj_sil(&self, sohbet: i64, mesaj: i64) {
        let _ = self.api("deleteMessage", json!({ "chat_id": sohbet, "message_id": mesaj })).await;
    }

    fn dns_yaz(&self) {
        let metin: String = self.dns.iter().map(|d| format!("nameserver {d}\n")).collect();
        if metin.is_empty() || std::fs::read_to_string(RESOLV).ok().as_deref() == Some(metin.as_str()) {
            return;
        }
        let _ = std::fs::write(RESOLV, &metin);
    }

    // ---------- Ana döngü ----------

    pub async fn dongu(self, mut kapat: tokio::sync::watch::Receiver<bool>) {
        let mut bekleme = 5u64;
        loop {
            let a = kilit(&self.ayar).clone();
            kilit(&self.durum).program_var = self.prog.is_file();
            let bekle_neden: Option<(&str, String)> = if !a.aktif {
                Some(("kapali", t!("Telegram botu kapalı.", "The Telegram bot is off.").into()))
            } else if a.bot_anahtari.is_empty() || a.api_id.is_empty() || a.api_hash.is_empty() {
                Some(("eksik", t!("Bot anahtarı, api_id ve api_hash girilmeli.", "Enter the bot token, api_id and api_hash.").into()))
            } else if !self.prog.is_file() {
                Some(("hata", tf!("telegram-bot-api bulunamadı ({})", "telegram-bot-api not found ({})", self.prog.display())))
            } else {
                None
            };
            if let Some((d, a)) = bekle_neden {
                self.durum_ayarla(d, a);
                tokio::select! {
                    _ = self.yeniden.notified() => continue,
                    _ = kapat.changed() => return,
                }
            }
            match self.calistir(&a, &mut kapat).await {
                Calisma::Kapat => return,
                Calisma::Yeniden => {
                    bekleme = 5;
                    continue;
                }
                Calisma::Hata(h) => {
                    uyari!("Telegram: {h}");
                    self.durum_ayarla("hata", tf!("{h} ({bekleme} sn sonra yeniden denenecek)", "{h} (retrying in {bekleme} s)"));
                }
                Calisma::AyarHatasi(h) => {
                    uyari!("Telegram: {h}");
                    self.durum_ayarla("hata", h);
                    tokio::select! {
                        _ = self.yeniden.notified() => continue,
                        _ = kapat.changed() => return,
                    }
                }
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(bekleme)) => {}
                _ = self.yeniden.notified() => {}
                _ = kapat.changed() => return,
            }
            bekleme = (bekleme * 2).min(300);
        }
    }

    /// Bulut Bot API'den bir kez çıkış yapar (yerel sunucuya geçmeden önce gerekli).
    async fn buluttan_cik(&self, anahtar: &str) -> Result<(), Calisma> {
        let kimlik = bot_kimligi(anahtar);
        if kilit(&self.kayit).bulut_cikis == kimlik {
            return Ok(());
        }
        let a = anahtar.to_string();
        // Test için bulut adresi değiştirilebilir.
        let bulut = std::env::var("RS_TELEGRAM_BULUT").unwrap_or_else(|_| BULUT.to_string());
        let s = tokio::task::spawn_blocking(move || api_engelli(&bulut, &a, "logOut", &json!({}), Duration::from_secs(30)))
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
        match s {
            Ok(_) => {}
            Err(e) if e.starts_with("401") => {
                return Err(Calisma::AyarHatasi(t!("Bot anahtarı geçersiz (Telegram reddetti). @BotFather'dan anahtarı yeniden kopyala.", "Invalid bot token (Telegram rejected it). Copy the token from @BotFather again.").into()));
            }
            // Daha önce çıkış yapılmışsa da hata döner; sorun değil.
            Err(e) if e.starts_with("400") => {}
            Err(e) => {
                uyari!("Telegram: bulut çıkışı yapılamadı ({e}); yine de devam ediliyor.");
                return Ok(());
            }
        }
        kilit(&self.kayit).bulut_cikis = kimlik;
        self.kayit_kaydet();
        Ok(())
    }

    async fn calistir(&self, a: &TgAyar, kapat: &mut tokio::sync::watch::Receiver<bool>) -> Calisma {
        self.durum_ayarla("baslatiliyor", t!("Telegram sunucusu başlatılıyor...", "Starting the Telegram server..."));
        self.dns_yaz();
        if let Err(c) = self.buluttan_cik(&a.bot_anahtari).await {
            return c;
        }
        let veri = self.klasor.join("sunucu");
        let gecici = self.klasor.join("sunucu-gecici");
        let _ = std::fs::create_dir_all(&veri);
        let _ = std::fs::create_dir_all(&gecici);
        let _ = std::fs::create_dir_all(self.gecici_klasor());
        let mut k = Command::new(&self.prog);
        k.arg("--local")
            .arg(format!("--api-id={}", a.api_id))
            .arg(format!("--api-hash={}", a.api_hash))
            .arg(format!("--http-port={}", self.port))
            .arg("--http-ip-address=127.0.0.1")
            .arg(format!("--dir={}", veri.display()))
            .arg(format!("--temp-dir={}", gecici.display()))
            .arg(format!("--log={}", self.klasor.join("sunucu.log").display()))
            .arg("--verbosity=1")
            .arg("--log-max-file-size=2000000")
            .env("HOME", &self.klasor)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut cocuk = match k.spawn() {
            Ok(c) => c,
            Err(e) => return Calisma::Hata(tf!("telegram-bot-api başlatılamadı: {e}", "could not start telegram-bot-api: {e}")),
        };
        // Hazır olmasını bekle.
        let mut ben_bilgisi = None;
        for _ in 0..60 {
            tokio::select! {
                s = cocuk.wait() => {
                    let mut hata = String::new();
                    if let Some(mut e) = cocuk.stderr.take() {
                        use tokio::io::AsyncReadExt;
                        let _ = e.read_to_string(&mut hata).await;
                    }
                    return Calisma::Hata(tf!("telegram-bot-api kapandı ({}): {}", "telegram-bot-api closed ({}): {}", s.map(|s| s.to_string()).unwrap_or_default(), kisalt(hata.trim(), 300)));
                }
                _ = kapat.changed() => return Calisma::Kapat,
                _ = tokio::time::sleep(Duration::from_secs(1)) => {}
            }
            match self.api_sureli("getMe", json!({}), Duration::from_secs(20)).await {
                Ok(v) => {
                    ben_bilgisi = Some(v);
                    break;
                }
                Err(e) if e.starts_with("401") => {
                    return Calisma::AyarHatasi(t!("Bot anahtarı geçersiz (Telegram reddetti).", "Invalid bot token (Telegram rejected it).").into());
                }
                Err(_) => {}
            }
        }
        let Some(ben) = ben_bilgisi else {
            return Calisma::Hata(t!("Telegram sunucusu yanıt vermedi (api_id/api_hash doğru mu, internet var mı?)", "The Telegram server did not answer (are api_id/api_hash correct, is there internet?)").into());
        };
        let s = |k: &str| ben.get(k).and_then(|x| x.as_str()).map(str::to_string);
        {
            let mut d = kilit(&self.durum);
            d.bot_adi = s("first_name");
            d.kullanici_adi = s("username");
            d.grup_mesajlari = ben.get("can_read_all_group_messages").and_then(|x| x.as_bool());
            d.durum = "bagli".into();
            d.aciklama = match kilit(&self.kayit).sahip {
                Some(_) => t!("Bağlı.", "Connected.").into(),
                None => tf!("Bağlı. Sahip olmak için Telegram'da @{} botuna özelden /start yaz.", "Connected. To become the owner, send /start to @{} in a private chat on Telegram.", s("username").unwrap_or_default()),
            };
        }
        bilgi!("Telegram botu bağlandı: @{}", s("username").unwrap_or_default());
        let _ = self
            .api("setMyCommands", json!({ "commands": [
                { "command": t!("durum", "status"), "description": t!("Telefonun durumu", "Phone status") },
                { "command": t!("isler", "jobs"), "description": t!("Süren işler", "Running jobs") },
                { "command": t!("yardim", "help"), "description": t!("Nasıl kullanılır", "How to use") },
            ]}))
            .await;

        let mut sira: i64 = 0;
        loop {
            let istek = self.api_sureli(
                "getUpdates",
                json!({ "offset": sira, "timeout": 50, "allowed_updates": ["message", "channel_post", "callback_query", "my_chat_member"] }),
                Duration::from_secs(75),
            );
            tokio::select! {
                s = cocuk.wait() => {
                    return Calisma::Hata(tf!("telegram-bot-api beklenmedik şekilde kapandı ({})", "telegram-bot-api closed unexpectedly ({})", s.map(|s| s.to_string()).unwrap_or_default()));
                }
                _ = self.yeniden.notified() => {
                    bilgi!("Telegram yeniden başlatılıyor (ayar değişti).");
                    self.durum_ayarla("baslatiliyor", t!("Yeniden başlatılıyor...", "Restarting..."));
                    return Calisma::Yeniden;
                }
                _ = kapat.changed() => return Calisma::Kapat,
                y = istek => match y {
                    Ok(Value::Array(guncellemeler)) => {
                        for u in guncellemeler {
                            if let Some(i) = u.get("update_id").and_then(|i| i.as_i64()) {
                                sira = sira.max(i + 1);
                            }
                            let ben = self.clone();
                            tokio::spawn(async move { ben.guncelleme_isle(u).await });
                        }
                    }
                    Ok(_) => {}
                    Err(e) if e.starts_with("401") => {
                        return Calisma::AyarHatasi(t!("Bot anahtarı geçersiz (Telegram reddetti).", "Invalid bot token (Telegram rejected it).").into());
                    }
                    Err(e) => {
                        uyari!("Telegram güncellemeleri alınamadı: {e}");
                        tokio::time::sleep(Duration::from_secs(3)).await;
                    }
                }
            }
        }
    }

    // ---------- Gelen güncellemeler ----------

    async fn guncelleme_isle(&self, u: Value) {
        if let Some(m) = u.get("my_chat_member") {
            self.uyelik_degisti(m).await;
        } else if let Some(m) = u.get("message") {
            self.mesaj_isle(m, false).await;
        } else if let Some(m) = u.get("channel_post") {
            self.mesaj_isle(m, true).await;
        } else if let Some(c) = u.get("callback_query") {
            self.dugme_isle(c).await;
        }
    }

    fn sahip_mi(&self, kisi: Option<i64>) -> bool {
        let s = kilit(&self.kayit).sahip;
        s.is_some() && s == kisi
    }

    async fn uyelik_degisti(&self, m: &Value) {
        let sohbet = &m["chat"];
        let Some(id) = sohbet["id"].as_i64() else { return };
        let tur = sohbet["type"].as_str().unwrap_or("").to_string();
        if tur == "private" {
            return;
        }
        let ad = sohbet["title"].as_str().unwrap_or(t!("Grup", "Group")).to_string();
        let ekleyen = m["from"]["id"].as_i64();
        let yeni = m["new_chat_member"]["status"].as_str().unwrap_or("");
        if matches!(yeni, "member" | "administrator") {
            if !self.sahip_mi(ekleyen) {
                uyari!("Telegram: sahibi olmayan biri botu '{ad}' grubuna ekledi; çıkılıyor.");
                let _ = self.api("leaveChat", json!({ "chat_id": id })).await;
                return;
            }
            let yeni_mi = {
                let mut k = kilit(&self.kayit);
                let var = k.gruplar.iter().any(|g| g.id == id);
                k.gruplar.retain(|g| g.id != id);
                k.gruplar.push(Grup { id, ad: ad.clone(), tur: tur.clone() });
                !var
            };
            self.kayit_kaydet();
            if yeni_mi {
                bilgi!("Telegram: '{ad}' grubuna eklendi.");
                if tur != "channel" {
                    let gm = kilit(&self.durum).grup_mesajlari;
                    let mut metin = String::from(t!("Hazırım. Bu gruba link atınca dosyayı indirip buraya yüklerim.", "Ready. Post a link in this group and I'll download the file and upload it here."));
                    if gm == Some(false) && yeni != "administrator" {
                        metin.push_str(t!("\n\n⚠️ Şu an gruptaki düz mesajları göremiyorum. @BotFather'da /setprivacy → Disable yap ya da beni yönetici yap.", "\n\n⚠️ Right now I can't see plain messages in this group. Go to @BotFather → /setprivacy → Disable, or make me an admin."));
                    }
                    self.mesaj(id, &metin, None, None).await;
                }
            }
        } else if matches!(yeni, "left" | "kicked") {
            kilit(&self.kayit).gruplar.retain(|g| g.id != id);
            self.kayit_kaydet();
            bilgi!("Telegram: '{ad}' grubundan çıkarıldı.");
        }
    }

    async fn mesaj_isle(&self, m: &Value, kanal: bool) {
        let Some(sohbet) = m["chat"]["id"].as_i64() else { return };
        let Some(mesaj_id) = m["message_id"].as_i64() else { return };
        let tur = m["chat"]["type"].as_str().unwrap_or("");
        let kimden = m["from"]["id"].as_i64();
        let metin = m["text"].as_str().or_else(|| m["caption"].as_str()).unwrap_or("").to_string();

        if tur == "private" {
            let sahip = kilit(&self.kayit).sahip;
            if sahip.is_none() {
                if let Some(k) = kimden {
                    let ad = [m["from"]["first_name"].as_str(), m["from"]["last_name"].as_str()]
                        .iter()
                        .flatten()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" ");
                    let ad = match m["from"]["username"].as_str() {
                        Some(u) => format!("{ad} (@{u})"),
                        None => ad,
                    };
                    {
                        let mut kk = kilit(&self.kayit);
                        kk.sahip = Some(k);
                        kk.sahip_ad = ad.clone();
                    }
                    self.kayit_kaydet();
                    kilit(&self.durum).aciklama = t!("Bağlı.", "Connected.").into();
                    bilgi!("Telegram: bot sahibi kaydedildi: {ad}");
                    let gm = kilit(&self.durum).grup_mesajlari;
                    let metin = tf!("✅ Artık bu botun sahibisin.\n\n{}", "✅ You are now the owner of this bot.\n\n{}", yardim_metni(gm));
                    self.mesaj(sohbet, &metin, None, None).await;
                    return;
                }
            }
            if !self.sahip_mi(kimden) {
                return;
            }
        } else if kanal {
            if !kilit(&self.kayit).gruplar.iter().any(|g| g.id == sohbet) {
                return;
            }
        } else {
            if !self.sahip_mi(kimden) {
                return;
            }
            // Bot sahibinden önce eklendiyse grup listede olmayabilir.
            let ad = m["chat"]["title"].as_str().unwrap_or(t!("Grup", "Group")).to_string();
            let eklendi = {
                let mut k = kilit(&self.kayit);
                if k.gruplar.iter().any(|g| g.id == sohbet) {
                    false
                } else {
                    k.gruplar.push(Grup { id: sohbet, ad, tur: tur.to_string() });
                    true
                }
            };
            if eklendi {
                self.kayit_kaydet();
            }
        }

        let komut = metin.split_whitespace().next().unwrap_or("").split('@').next().unwrap_or("").to_lowercase();
        match komut.as_str() {
            "/start" | "/yardim" | "/help" => {
                let gm = kilit(&self.durum).grup_mesajlari;
                self.mesaj(sohbet, &yardim_metni(gm), Some(mesaj_id), None).await;
                return;
            }
            "/durum" | "/status" => {
                let t = self.durum_metni();
                self.mesaj(sohbet, &t, Some(mesaj_id), None).await;
                return;
            }
            "/isler" | "/jobs" => {
                let t = self.isler_metni();
                self.mesaj(sohbet, &t, Some(mesaj_id), None).await;
                return;
            }
            "/cerezsil" | "/clearcookies" => {
                let var = std::fs::remove_file(self.video.cerez_yolu()).is_ok();
                let t = if var { t!("🍪 Kayıtlı çerezler silindi.", "🍪 Saved cookies deleted.") } else { t!("Kayıtlı çerez yok.", "No saved cookies.") };
                self.mesaj(sohbet, t, Some(mesaj_id), None).await;
                return;
            }
            _ => {}
        }
        let mut linkler = linkleri_bul(&metin);
        // Metin bağlantıları (görünen yazı farklı, arkasında link).
        if let Some(Value::Array(ogeler)) = m.get("entities").or_else(|| m.get("caption_entities")) {
            for o in ogeler {
                if let Some(u) = o["url"].as_str() {
                    if crate::indirme::link_gecerli(u) && !linkler.iter().any(|x| x == u) && linkler.len() < 5 {
                        linkler.push(u.to_string());
                    }
                }
            }
        }
        // .torrent dosyası gönderildiyse
        if let Some(belge) = m.get("document") {
            let ad = belge["file_name"].as_str().unwrap_or("");
            let kucuk = ad.to_lowercase();
            if kucuk.ends_with(".txt") && (kucuk.contains("cookie") || kucuk.contains("cerez") || kucuk.contains("çerez")) {
                if let Some(fid) = belge["file_id"].as_str() {
                    let ben = self.clone();
                    let fid = fid.to_string();
                    let ozel = tur == "private";
                    tokio::spawn(async move { ben.cerez_al(sohbet, mesaj_id, fid, ozel).await });
                }
                return;
            }
            if kucuk.ends_with(".torrent") {
                if let Some(fid) = belge["file_id"].as_str() {
                    let ben = self.clone();
                    let (fid, ad) = (fid.to_string(), ad.to_string());
                    let sohbet_adi = self.sohbet_adi(sohbet);
                    tokio::spawn(async move { ben.torrent_isi(sohbet, mesaj_id, fid, ad, sohbet_adi).await });
                }
            }
        }
        let sohbet_adi = self.sohbet_adi(sohbet);
        for l in linkler {
            let ben = self.clone();
            let sa = sohbet_adi.clone();
            tokio::spawn(async move { ben.link_isi(sohbet, mesaj_id, l, sa).await });
        }
    }

    fn sohbet_adi(&self, sohbet: i64) -> String {
        kilit(&self.kayit).gruplar.iter().find(|g| g.id == sohbet).map(|g| g.ad.clone()).unwrap_or_else(|| t!("Özel sohbet", "Private chat").into())
    }

    fn durum_metni(&self) -> String {
        let p = kilit(&self.pil).clone();
        let u = kilit(&self.uzak).clone();
        let disk = crate::web::disk_bilgisi(&self.kok);
        let mut s = String::from("<b>Redmi Sunucu</b>\n");
        if let Some(y) = p.yuzde {
            s.push_str(&tf!("🔋 Pil: %{y}", "🔋 Battery: {y}%"));
            if let Some(t) = p.sicaklik {
                s.push_str(&format!(" · {t:.1} °C"));
            }
            if let Some(d) = &p.durum {
                s.push_str(&format!(" · {}", kacis(d)));
            }
            s.push('\n');
        }
        if let Some(d) = disk {
            s.push_str(&tf!("💾 Boş alan: {} / {}\n", "💾 Free space: {} / {}\n", boyut_yaz(d.bos), boyut_yaz(d.toplam)));
        }
        s.push_str(&tf!("🌐 Uzaktan erişim: {}\n", "🌐 Remote access: {}\n", kacis(&u.aciklama)));
        let aktif = kilit(&self.isler).iter().filter(|x| !matches!(x.durum.as_str(), "bitti" | "hata" | "iptal")).count();
        s.push_str(&tf!("📦 Süren iş: {aktif}\n🧩 Sürüm: {}", "📦 Running jobs: {aktif}\n🧩 Version: {}", crate::web::SURUM));
        s
    }

    fn isler_metni(&self) -> String {
        let l = kilit(&self.isler).clone();
        let aktif: Vec<_> = l.iter().filter(|x| !matches!(x.durum.as_str(), "bitti" | "hata" | "iptal")).collect();
        if aktif.is_empty() {
            return t!("Süren iş yok.", "No running jobs.").into();
        }
        aktif
            .iter()
            .map(|x| format!("• <b>{}</b> → {}\n  {} {}", kacis(&kisalt(&x.ad, 60)), kacis(&x.sohbet), kacis(&x.asama), if x.toplam > 0 { ilerleme_cubugu(x.inen, x.toplam) } else { String::new() }))
            .collect::<Vec<_>>()
            .join("\n")
    }

    // ---------- Link işi ----------

    async fn link_isi(&self, sohbet: i64, yanit: i64, link: String, sohbet_adi: String) {
        let is_id = self.is_ekle(&kisalt(&link, 80), &sohbet_adi);
        let Some(dm) = self.mesaj(sohbet, t!("🔎 Link inceleniyor…", "🔎 Checking the link…"), Some(yanit), None).await else {
            self.is_bitir(&is_id, "hata", t!("Hata", "Error"), Some(t!("Telegram'a mesaj gönderilemedi", "Could not send a message to Telegram").into()));
            return;
        };
        if dogrudan_dosya_mi(&link) {
            self.aria_baslat(&is_id, sohbet, dm, yanit, &link, None).await;
            return;
        }
        if !self.video.hazir() {
            // Telefon yeni açıldıysa yt-dlp hazırlanıyor olabilir; biraz bekle.
            self.duzenle(sohbet, dm, t!("⏳ Video indirici hazırlanıyor…", "⏳ Preparing the video downloader…"), None).await;
            for _ in 0..90 {
                if self.video.hazir() {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
        if !self.video.hazir() {
            self.duzenle(sohbet, dm, t!("❌ Video indirici hazır değil, biraz sonra tekrar dene.", "❌ The video downloader is not ready, try again in a moment."), None).await;
            self.is_bitir(&is_id, "hata", t!("Hata", "Error"), Some(t!("video indirici hazır değil", "video downloader not ready").into()));
            return;
        }
        if crate::video::oto_site_mi(&link) {
            self.oto_isi(&is_id, sohbet, dm, yanit, &link).await;
            return;
        }
        let v = match self.video.bilgi(&link).await {
            Ok(v) => v,
            Err(e) => {
                self.duzenle(sohbet, dm, &format!("❌ {}", kacis(&e)), None).await;
                self.is_bitir(&is_id, "hata", t!("Hata", "Error"), Some(e));
                return;
            }
        };
        let baslik = v["baslik"].as_str().unwrap_or("video").to_string();
        let anahtar = v["anahtar"].as_str().unwrap_or("").to_string();
        // Site sayfası değil de akış/dosya linkiyse (IDM'den kopyalanan) ve tek görüntü seçeneği
        // varsa sormaya gerek yok.
        let secenekler = v["secenekler"].as_array().cloned().unwrap_or_default();
        let videolar: Vec<&Value> = secenekler.iter().filter(|s| s["tur"] == "video").collect();
        if v["site"].as_str().map(|s| s.eq_ignore_ascii_case("generic") || s.eq_ignore_ascii_case("html5mediaembed")).unwrap_or(false) && videolar.len() <= 1 {
            if let Some(sec) = videolar.first().copied().or(secenekler.first()).and_then(|s| s["id"].as_str()) {
                let b = Bekleyen { is_id, anahtar, sohbet, durum_mesaj: dm, yanit, baslik, zaman: Instant::now() };
                self.secimi_baslat(b, sec).await;
                return;
            }
        }
        self.is_guncelle(&is_id, |x| {
            x.ad = baslik.clone();
            x.durum = "secim".into();
            x.asama = t!("Kalite seçimi bekleniyor", "Waiting for quality choice").into();
        });
        let kisa = is_id.trim_start_matches('t').chars().rev().take(10).collect::<String>();
        let mut satirlar: Vec<Value> = Vec::new();
        let mut satir: Vec<Value> = Vec::new();
        for s in v["secenekler"].as_array().cloned().unwrap_or_default() {
            let id = s["id"].as_str().unwrap_or("").to_string();
            let mut yazi = s["ad"].as_str().unwrap_or("").to_string();
            if let Some(b) = s["boyut"].as_u64() {
                yazi.push_str(&format!(" · {}", boyut_yaz(b)));
                if b > EN_BUYUK {
                    yazi.push_str(" ✂️");
                }
            }
            let veri = format!("s|{kisa}|{id}");
            if veri.len() > 64 {
                continue;
            }
            satir.push(json!({ "text": yazi, "callback_data": veri }));
            if satir.len() == 2 {
                satirlar.push(Value::Array(std::mem::take(&mut satir)));
            }
        }
        if !satir.is_empty() {
            satirlar.push(Value::Array(satir));
        }
        satirlar.push(json!([{ "text": t!("✖ Vazgeç", "✖ Cancel"), "callback_data": format!("x|{kisa}") }]));
        {
            let mut b = kilit(&self.bekleyen);
            b.retain(|_, x| x.zaman.elapsed() < Duration::from_secs(3600));
            b.insert(kisa, Bekleyen { is_id, anahtar, sohbet, durum_mesaj: dm, yanit, baslik: baslik.clone(), zaman: Instant::now() });
        }
        let mut metin = format!("🎬 <b>{}</b>", kacis(&kisalt(&baslik, 200)));
        if let Some(k) = v["kanal"].as_str() {
            metin.push_str(&format!("\n{}", kacis(k)));
        }
        if let Some(sure) = v["sure"].as_u64() {
            metin.push_str(&format!(" · {}:{:02}", sure / 60, sure % 60));
        }
        metin.push_str(t!("\n\nHangi kalitede yükleyeyim?", "\n\nWhich quality should I upload?"));
        self.duzenle(sohbet, dm, &metin, Some(json!({ "inline_keyboard": satirlar }))).await;
    }

    async fn dugme_isle(&self, c: &Value) {
        let cid = c["id"].as_str().unwrap_or("").to_string();
        let kimden = c["from"]["id"].as_i64();
        let veri = c["data"].as_str().unwrap_or("").to_string();
        let cevapla = |metin: &str| json!({ "callback_query_id": cid, "text": metin });
        if !self.sahip_mi(kimden) {
            let _ = self.api("answerCallbackQuery", cevapla(t!("Bu düğme yalnız bot sahibi için.", "This button is only for the bot owner."))).await;
            return;
        }
        let parca: Vec<&str> = veri.split('|').collect();
        match parca.as_slice() {
            ["s", kisa, secenek] => {
                let b = kilit(&self.bekleyen).remove(*kisa);
                let Some(b) = b else {
                    let _ = self.api("answerCallbackQuery", cevapla(t!("Bu seçimin süresi doldu; linki yeniden at.", "This choice has expired; post the link again."))).await;
                    return;
                };
                let _ = self.api("answerCallbackQuery", cevapla(t!("Tamam, indiriyorum.", "OK, downloading."))).await;
                self.secimi_baslat(b, secenek).await;
            }
            ["x", kisa] => {
                let b = kilit(&self.bekleyen).remove(*kisa);
                let _ = self.api("answerCallbackQuery", cevapla(t!("Vazgeçildi.", "Cancelled."))).await;
                if let Some(b) = b {
                    self.mesaj_sil(b.sohbet, b.durum_mesaj).await;
                    self.is_bitir(&b.is_id, "iptal", t!("Vazgeçildi", "Cancelled"), None);
                }
            }
            ["i", is_id] => {
                let id = format!("t{is_id}");
                let sonuc = self.iptal(&id).await;
                let _ = self
                    .api("answerCallbackQuery", cevapla(if sonuc.is_ok() { t!("İptal ediliyor…", "Cancelling…") } else { t!("İş bulunamadı.", "Job not found.") }))
                    .await;
            }
            _ => {
                let _ = self.api("answerCallbackQuery", cevapla("")).await;
            }
        }
    }

    /// Seçilen (ya da kendiliğinden seçilen) kaliteyi indirmeye başlar.
    async fn secimi_baslat(&self, b: Bekleyen, secenek: &str) {
        match self.video.indir(&b.anahtar, secenek, false) {
            Ok(vid) => {
                kilit(&self.kaynaklar).insert(b.is_id.clone(), Kaynak::Video(vid.clone()));
                self.is_guncelle(&b.is_id, |x| {
                    x.ad = b.baslik.clone();
                    x.durum = "sirada".into();
                    x.asama = t!("Sırada", "Queued").into();
                });
                let ben = self.clone();
                tokio::spawn(async move { ben.video_takip(b, vid).await });
            }
            Err(e) => {
                self.duzenle(b.sohbet, b.durum_mesaj, &format!("❌ {}", kacis(&e)), None).await;
                self.is_bitir(&b.is_id, "hata", t!("Hata", "Error"), Some(e));
            }
        }
    }

    /// Instagram, TikTok gibi sitelerde sormadan indirip yükler.
    async fn oto_isi(&self, is_id: &str, sohbet: i64, dm: i64, yanit: i64, link: &str) {
        self.is_guncelle(is_id, |x| {
            x.durum = "indiriliyor".into();
            x.asama = t!("İndiriliyor", "Downloading").into();
        });
        self.duzenle(sohbet, dm, t!("⬇️ İndiriliyor…", "⬇️ Downloading…"), Some(Self::iptal_dugmesi(is_id))).await;
        let durdur = Arc::new(Notify::new());
        kilit(&self.kaynaklar).insert(is_id.to_string(), Kaynak::Oto(durdur.clone()));
        let sonuc = self.video.oto_indir(link, durdur).await;
        kilit(&self.kaynaklar).remove(is_id);
        let s = match sonuc {
            Ok(s) => s,
            Err(e) => {
                if e == crate::video::IPTAL || self.iptal_mi(is_id) {
                    self.mesaj_sil(sohbet, dm).await;
                    self.is_bitir(is_id, "iptal", t!("İptal edildi", "Cancelled"), None);
                } else {
                    self.duzenle(sohbet, dm, &format!("❌ {}", kacis(&e)), None).await;
                    self.is_bitir(is_id, "hata", t!("Hata", "Error"), Some(e));
                }
                return;
            }
        };
        self.is_guncelle(is_id, |x| x.ad = s.baslik.clone());
        if s.dosyalar.len() >= 2 && self.album_gonder(is_id, sohbet, dm, yanit, &s.dosyalar, &s.baslik).await {
            for d in &s.dosyalar {
                let _ = std::fs::remove_file(d);
            }
            let _ = std::fs::remove_dir(&s.klasor);
            self.mesaj_sil(sohbet, dm).await;
            bilgi!("Telegram'a albüm yüklendi: {} ({} dosya)", s.baslik, s.dosyalar.len());
            self.is_bitir(is_id, "bitti", t!("Yüklendi", "Uploaded"), None);
            return;
        }
        // Albümün bir kısmı gittiyse o dosyalar silinmiştir; kalanlar tek tek gider.
        let kalan: Vec<PathBuf> = s.dosyalar.into_iter().filter(|d| d.is_file()).collect();
        self.yukle_ve_sil(is_id, sohbet, dm, yanit, kalan, &s.baslik).await;
        let _ = std::fs::remove_dir(&s.klasor);
    }

    /// Fotoğraf ve videoları 10'arlı albüm olarak gönderir. Olmazsa (büyük dosya, başka tür)
    /// false döner; dosyalar tek tek gönderilir.
    async fn album_gonder(&self, is_id: &str, sohbet: i64, dm: i64, yanit: i64, dosyalar: &[PathBuf], baslik: &str) -> bool {
        let tur = |d: &Path| -> Option<&'static str> {
            let u = d.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let b = std::fs::metadata(d).map(|m| m.len()).unwrap_or(u64::MAX);
            match u.as_str() {
                "jpg" | "jpeg" | "png" | "webp" if b <= 10 * 1024 * 1024 => Some("photo"),
                "mp4" | "m4v" | "mov" if b <= tek_parca_siniri() => Some("video"),
                _ => None,
            }
        };
        let Some(turler) = dosyalar.iter().map(|d| tur(d)).collect::<Option<Vec<_>>>() else { return false };
        let toplam: u64 = dosyalar.iter().filter_map(|d| std::fs::metadata(d).ok()).map(|m| m.len()).sum();
        self.is_guncelle(is_id, |x| {
            x.durum = "yukleniyor".into();
            x.asama = t!("Telegram'a yükleniyor", "Uploading to Telegram").into();
            x.inen = 0;
            x.toplam = toplam;
        });
        self.duzenle(sohbet, dm, &tf!("⬆️ <b>{}</b>\nTelegram'a yükleniyor · {} dosya · {}", "⬆️ <b>{}</b>\nUploading to Telegram · {} files · {}", kacis(&kisalt(baslik, 200)), dosyalar.len(), boyut_yaz(toplam)), None).await;
        let _izin = match self.yukleme_sira.acquire().await {
            Ok(i) => i,
            Err(_) => return false,
        };
        let ogeler: Vec<(&PathBuf, &str)> = dosyalar.iter().zip(turler).collect();
        for (i, grup) in ogeler.chunks(10).enumerate() {
            let medya: Vec<Value> = grup
                .iter()
                .enumerate()
                .map(|(j, (d, t))| {
                    let mut m = json!({ "type": t, "media": dosya_uri(d) });
                    if *t == "video" {
                        m["supports_streaming"] = json!(true);
                    }
                    if i == 0 && j == 0 {
                        m["caption"] = json!(kisalt(baslik, 1000));
                    }
                    m
                })
                .collect();
            let mut g = json!({ "chat_id": sohbet, "media": medya });
            if i == 0 {
                g["reply_parameters"] = json!({ "message_id": yanit, "allow_sending_without_reply": true });
            }
            if let Err(e) = self.api_sureli("sendMediaGroup", g, Duration::from_secs(3600)).await {
                uyari!("Albüm gönderilemedi ({e}); dosyalar tek tek gönderilecek.");
                // İlk grup gittiyse kalanlar tek tek gitsin diye gidenleri sil.
                for (d, _) in ogeler.iter().take(i * 10) {
                    let _ = std::fs::remove_file(d);
                }
                return false;
            }
        }
        true
    }

    /// Bota gönderilen cookies.txt dosyasını kaydeder (Instagram gibi giriş isteyen siteler için).
    async fn cerez_al(&self, sohbet: i64, mesaj_id: i64, file_id: String, ozel: bool) {
        // Çerezler giriş bilgisi sayılır: sohbette kalmasın.
        let _ = self.api("deleteMessage", json!({ "chat_id": sohbet, "message_id": mesaj_id })).await;
        if !ozel {
            self.mesaj(sohbet, t!("🍪 Çerez dosyasını grupta değil, bana özelden gönder. Gruptaki mesajı sildim; silinmediyse sen sil.", "🍪 Send the cookie file to me in a private chat, not in the group. I deleted the group message; if it wasn't deleted, delete it yourself."), None, None).await;
            return;
        }
        let yol = match self.api("getFile", json!({ "file_id": file_id })).await {
            Ok(v) => v["file_path"].as_str().map(PathBuf::from),
            Err(e) => {
                self.mesaj(sohbet, &tf!("❌ Çerez dosyası alınamadı: {}", "❌ Could not get the cookie file: {}", kacis(&e)), None, None).await;
                return;
            }
        };
        let Some(metin) = yol.as_ref().and_then(|y| std::fs::read_to_string(y).ok()) else {
            self.mesaj(sohbet, t!("❌ Çerez dosyası okunamadı.", "❌ Could not read the cookie file."), None, None).await;
            return;
        };
        if let Some(y) = &yol {
            let _ = std::fs::remove_file(y);
        }
        match cerez_dosyasi_ozet(&metin) {
            Ok((adet, siteler)) => {
                let hedef = self.video.cerez_yolu();
                let yazildi = std::fs::write(&hedef, metin.as_bytes());
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&hedef, std::fs::Permissions::from_mode(0o600));
                }
                match yazildi {
                    Ok(()) => {
                        bilgi!("Telegram: çerez dosyası kaydedildi ({adet} çerez)");
                        let t = tf!("🍪 Çerezler kaydedildi: {adet} çerez ({}).\nGüvenlik için mesajını sildim. Silmek için /cerezsil.", "🍪 Cookies saved: {adet} cookies ({}).\nI deleted your message for safety. To delete them, use /clearcookies.",
                            kacis(&siteler.join(", "))
                        );
                        self.mesaj(sohbet, &t, None, None).await;
                    }
                    Err(e) => {
                        self.mesaj(sohbet, &tf!("❌ Çerezler kaydedilemedi: {}", "❌ Could not save the cookies: {}", kacis(&e.to_string())), None, None).await;
                    }
                }
            }
            Err(e) => {
                self.mesaj(sohbet, &format!("❌ {}", kacis(&e)), None, None).await;
            }
        }
    }

    fn iptal_dugmesi(is_id: &str) -> Value {
        json!({ "inline_keyboard": [[{ "text": t!("✖ İptal", "✖ Cancel"), "callback_data": format!("i|{}", is_id.trim_start_matches('t')) }]] })
    }

    async fn video_takip(&self, b: Bekleyen, vid: String) {
        let baslik = kacis(&kisalt(&b.baslik, 200));
        let mut son_metin = String::new();
        let mut son_duzenleme = Instant::now() - Duration::from_secs(60);
        let dosya = loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let Some(v) = self.video.liste().into_iter().find(|x| x.id == vid) else {
                self.duzenle(b.sohbet, b.durum_mesaj, &tf!("❌ <b>{baslik}</b>\nİndirme kayboldu.", "❌ <b>{baslik}</b>\nThe download disappeared."), None).await;
                self.is_bitir(&b.is_id, "hata", t!("Hata", "Error"), Some(t!("indirme bulunamadı", "download not found").into()));
                return;
            };
            match v.durum.as_str() {
                "bitti" => break v.dosya.map(|d| self.kok.join(d)),
                "hata" | "iptal" => {
                    let iptal = v.durum == "iptal" || self.iptal_mi(&b.is_id);
                    let _ = self.video.iptal(&vid);
                    if iptal {
                        self.mesaj_sil(b.sohbet, b.durum_mesaj).await;
                        self.is_bitir(&b.is_id, "iptal", t!("İptal edildi", "Cancelled"), None);
                    } else {
                        let h = v.hata.unwrap_or_else(|| "indirilemedi".into());
                        self.duzenle(b.sohbet, b.durum_mesaj, &tf!("❌ <b>{baslik}</b>\n{}", "❌ <b>{baslik}</b>\n{}", kacis(&h)), None).await;
                        self.is_bitir(&b.is_id, "hata", t!("Hata", "Error"), Some(h));
                    }
                    return;
                }
                _ => {}
            }
            self.is_guncelle(&b.is_id, |x| {
                x.durum = if v.durum == "sirada" { "sirada" } else { "indiriliyor" }.into();
                x.asama = v.asama.clone();
                x.inen = v.inen;
                x.toplam = v.toplam;
            });
            let mut metin = format!("⬇️ <b>{baslik}</b>\n{} · {}", kacis(&v.secenek), kacis(&v.asama));
            if v.toplam > 0 && v.durum == "aktif" {
                metin.push_str(&format!("\n{}", ilerleme_cubugu(v.inen, v.toplam)));
                if v.hiz > 0 {
                    metin.push_str(&tf!(" · {}/sn", " · {}/s", boyut_yaz(v.hiz)));
                }
            }
            if metin != son_metin && son_duzenleme.elapsed() >= Duration::from_secs(5) {
                self.duzenle(b.sohbet, b.durum_mesaj, &metin, Some(Self::iptal_dugmesi(&b.is_id))).await;
                son_metin = metin;
                son_duzenleme = Instant::now();
            }
        };
        let _ = self.video.iptal(&vid);
        kilit(&self.kaynaklar).remove(&b.is_id);
        let Some(dosya) = dosya.filter(|d| d.is_file()) else {
            self.duzenle(b.sohbet, b.durum_mesaj, &tf!("❌ <b>{baslik}</b>\nİndirilen dosya bulunamadı.", "❌ <b>{baslik}</b>\nThe downloaded file was not found."), None).await;
            self.is_bitir(&b.is_id, "hata", t!("Hata", "Error"), Some(t!("dosya bulunamadı", "file not found").into()));
            return;
        };
        self.yukle_ve_sil(&b.is_id, b.sohbet, b.durum_mesaj, b.yanit, vec![dosya], &b.baslik).await;
    }

    // ---------- aria2 (doğrudan dosya, torrent, magnet) ----------

    async fn torrent_isi(&self, sohbet: i64, yanit: i64, file_id: String, ad: String, sohbet_adi: String) {
        let is_id = self.is_ekle(&ad, &sohbet_adi);
        let Some(dm) = self.mesaj(sohbet, t!("🧲 Torrent dosyası alınıyor…", "🧲 Getting the torrent file…"), Some(yanit), None).await else { return };
        let yol = match self.api("getFile", json!({ "file_id": file_id })).await {
            Ok(v) => v["file_path"].as_str().map(PathBuf::from),
            Err(e) => {
                self.duzenle(sohbet, dm, &format!("❌ {}", kacis(&e)), None).await;
                self.is_bitir(&is_id, "hata", t!("Hata", "Error"), Some(e));
                return;
            }
        };
        let kod = match yol.and_then(|y| std::fs::read(y).ok()) {
            Some(b) => {
                use base64::Engine;
                base64::engine::general_purpose::STANDARD.encode(b)
            }
            None => {
                self.duzenle(sohbet, dm, t!("❌ Torrent dosyası okunamadı.", "❌ Could not read the torrent file."), None).await;
                self.is_bitir(&is_id, "hata", t!("Hata", "Error"), Some(t!("torrent okunamadı", "could not read the torrent").into()));
                return;
            }
        };
        self.aria_baslat(&is_id, sohbet, dm, yanit, &ad, Some(kod)).await;
    }

    async fn aria_baslat(&self, is_id: &str, sohbet: i64, dm: i64, yanit: i64, link: &str, torrent: Option<String>) {
        if !self.indirici.hazir() {
            self.duzenle(sohbet, dm, t!("❌ İndirici (aria2) hazır değil.", "❌ The downloader (aria2) is not ready."), None).await;
            self.is_bitir(is_id, "hata", t!("Hata", "Error"), Some(t!("aria2 hazır değil", "aria2 not ready").into()));
            return;
        }
        let sonuc = match &torrent {
            Some(k) => self.indirici.rpc("aria2.addTorrent", vec![json!(k)]).await,
            None => {
                // IDM'den kopyalanan akış linkleri: sunucular aria2'yi reddedebiliyor; tarayıcı gibi
                // görün ve linkin sitesinden geliyormuş gibi iste.
                let mut secenek = json!({ "user-agent": crate::video::TARAYICI });
                if let Some(r) = crate::video::tahmini_referer(link) {
                    secenek["referer"] = json!(r);
                }
                self.indirici.rpc("aria2.addUri", vec![json!([link]), secenek]).await
            }
        };
        let gid = match sonuc.map(|g| g.as_str().unwrap_or("").to_string()) {
            Ok(g) if !g.is_empty() => g,
            Ok(_) => {
                self.duzenle(sohbet, dm, t!("❌ İndirme eklenemedi.", "❌ Could not add the download."), None).await;
                self.is_bitir(is_id, "hata", t!("Hata", "Error"), Some(t!("indirme eklenemedi", "could not add the download").into()));
                return;
            }
            Err(e) => {
                self.duzenle(sohbet, dm, &format!("❌ {}", kacis(&e)), None).await;
                self.is_bitir(is_id, "hata", t!("Hata", "Error"), Some(e));
                return;
            }
        };
        bilgi!("Telegram: indirme eklendi ({})", kisalt(link, 100));
        kilit(&self.kaynaklar).insert(is_id.to_string(), Kaynak::Aria(gid.clone()));
        self.aria_takip(is_id, sohbet, dm, yanit, gid).await;
    }

    async fn aria_takip(&self, is_id: &str, sohbet: i64, dm: i64, yanit: i64, mut gid: String) {
        let alanlar = json!(["status", "followedBy", "files", "totalLength", "completedLength", "downloadSpeed", "errorMessage", "bittorrent"]);
        let mut son_metin = String::new();
        let mut son_duzenleme = Instant::now() - Duration::from_secs(60);
        let mut ad = String::new();
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let v = match self.indirici.rpc("aria2.tellStatus", vec![json!(gid), alanlar.clone()]).await {
                Ok(v) => v,
                Err(e) => {
                    if self.iptal_mi(is_id) {
                        self.mesaj_sil(sohbet, dm).await;
                        self.is_bitir(is_id, "iptal", t!("İptal edildi", "Cancelled"), None);
                    } else {
                        self.duzenle(sohbet, dm, &format!("❌ {}", kacis(&e)), None).await;
                        self.is_bitir(is_id, "hata", t!("Hata", "Error"), Some(e));
                    }
                    return;
                }
            };
            let g = crate::indirme::girdi_coz(&json!({
                "gid": gid, "status": v["status"], "totalLength": v["totalLength"], "completedLength": v["completedLength"],
                "downloadSpeed": v["downloadSpeed"], "files": v["files"], "bittorrent": v["bittorrent"], "errorMessage": v["errorMessage"],
            }));
            if let Some(g) = &g {
                if !g.ad.is_empty() {
                    ad = g.ad.clone();
                }
            }
            let durum = v["status"].as_str().unwrap_or("");
            match durum {
                "complete" => {
                    if let Some(sonraki) = v["followedBy"].as_array().and_then(|a| a.first()).and_then(|x| x.as_str()) {
                        // Magnet: önce bilgi indirildi, asıl indirme yeni bir kimlikle sürüyor.
                        let _ = self.indirici.rpc("aria2.removeDownloadResult", vec![json!(gid)]).await;
                        gid = sonraki.to_string();
                        kilit(&self.kaynaklar).insert(is_id.to_string(), Kaynak::Aria(gid.clone()));
                        continue;
                    }
                    let dosyalar: Vec<PathBuf> = v["files"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .iter()
                        .filter(|f| f["selected"].as_str() != Some("false"))
                        .filter_map(|f| f["path"].as_str())
                        .filter(|p| !p.is_empty() && !p.starts_with("[METADATA]"))
                        .map(PathBuf::from)
                        .filter(|p| p.is_file())
                        .collect();
                    let _ = self.indirici.rpc("aria2.removeDownloadResult", vec![json!(gid)]).await;
                    kilit(&self.kaynaklar).remove(is_id);
                    if dosyalar.is_empty() {
                        self.duzenle(sohbet, dm, t!("❌ İndirilen dosya bulunamadı.", "❌ The downloaded file was not found."), None).await;
                        self.is_bitir(is_id, "hata", t!("Hata", "Error"), Some(t!("dosya bulunamadı", "file not found").into()));
                        return;
                    }
                    let baslik = if ad.is_empty() { "dosya".to_string() } else { ad.clone() };
                    self.yukle_ve_sil(is_id, sohbet, dm, yanit, dosyalar, &baslik).await;
                    return;
                }
                "error" | "removed" => {
                    if durum == "removed" || self.iptal_mi(is_id) {
                        self.mesaj_sil(sohbet, dm).await;
                        self.is_bitir(is_id, "iptal", t!("İptal edildi", "Cancelled"), None);
                    } else {
                        let h = crate::video::hata_turkce(v["errorMessage"].as_str().unwrap_or("indirilemedi"));
                        let _ = self.indirici.iptal(&gid).await;
                        self.duzenle(sohbet, dm, &format!("❌ <b>{}</b>\n{}", kacis(&ad), kacis(&h)), None).await;
                        self.is_bitir(is_id, "hata", t!("Hata", "Error"), Some(h));
                    }
                    return;
                }
                _ => {}
            }
            let (inen, toplam, hiz) = g.as_ref().map(|g| (g.inen, g.toplam, g.hiz)).unwrap_or((0, 0, 0));
            if toplam > BOLME_SINIRI && v["bittorrent"].is_null() {
                let _ = self.indirici.iptal(&gid).await;
                let h = tf!("Dosya {}; en çok {} gönderilebilir.", "The file is {}; at most {} can be sent.", boyut_yaz(toplam), boyut_yaz(BOLME_SINIRI));
                self.duzenle(sohbet, dm, &format!("❌ <b>{}</b>\n{}", kacis(&ad), kacis(&h)), None).await;
                self.is_bitir(is_id, "hata", t!("Hata", "Error"), Some(h));
                return;
            }
            self.is_guncelle(is_id, |x| {
                if !ad.is_empty() {
                    x.ad = ad.clone();
                }
                x.durum = "indiriliyor".into();
                x.asama = if durum == "waiting" { t!("Sırada", "Queued") } else { t!("İndiriliyor", "Downloading") }.into();
                x.inen = inen;
                x.toplam = toplam;
            });
            let mut metin = format!("⬇️ <b>{}</b>\n", kacis(&kisalt(if ad.is_empty() { t!("Hazırlanıyor", "Preparing") } else { &ad }, 200)));
            if durum == "waiting" {
                metin.push_str(t!("Sırada", "Queued"));
            } else if toplam > 0 {
                metin.push_str(&ilerleme_cubugu(inen, toplam));
                if hiz > 0 {
                    metin.push_str(&tf!(" · {}/sn", " · {}/s", boyut_yaz(hiz)));
                }
            } else {
                metin.push_str(t!("Bağlanılıyor…", "Connecting…"));
            }
            if metin != son_metin && son_duzenleme.elapsed() >= Duration::from_secs(5) {
                self.duzenle(sohbet, dm, &metin, Some(Self::iptal_dugmesi(is_id))).await;
                son_metin = metin;
                son_duzenleme = Instant::now();
            }
        }
    }

    // ---------- Yükleme ----------

    /// Dosyaları gruba yükler, sonra telefondan siler. 2 GB'tan büyükler parça parça gider.
    async fn yukle_ve_sil(&self, is_id: &str, sohbet: i64, dm: i64, yanit: i64, dosyalar: Vec<PathBuf>, baslik: &str) {
        let toplam: u64 = dosyalar.iter().filter_map(|d| std::fs::metadata(d).ok()).map(|m| m.len()).sum();
        let adet = dosyalar.len();
        let mut hatalar: Vec<String> = Vec::new();
        let mut kalan: Vec<String> = Vec::new();
        for (i, d) in dosyalar.iter().enumerate() {
            if self.iptal_mi(is_id) {
                break;
            }
            let ad = d.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
            let boyut = std::fs::metadata(d).map(|m| m.len()).unwrap_or(0);
            let sira = if adet > 1 { format!(" ({}/{adet})", i + 1) } else { String::new() };
            self.is_guncelle(is_id, |x| {
                x.durum = "yukleniyor".into();
                x.asama = tf!("Telegram'a yükleniyor{sira}", "Uploading to Telegram{sira}");
                x.inen = 0;
                x.toplam = boyut;
            });
            self.duzenle(sohbet, dm, &tf!("⬆️ <b>{}</b>\nTelegram'a yükleniyor{sira} · {}", "⬆️ <b>{}</b>\nUploading to Telegram{sira} · {}", kacis(&kisalt(&ad, 200)), boyut_yaz(boyut)), None).await;
            let aciklama = if adet == 1 { baslik.to_string() } else { ad.clone() };
            if let Err(e) = self.gonder(is_id, sohbet, Some(dm), Some(yanit), d, &aciklama).await {
                uyari!("Telegram'a yüklenemedi ({ad}): {e}");
                hatalar.push(format!("{ad}: {e}"));
                let goreli = d.strip_prefix(&self.kok).map(|p| p.display().to_string()).unwrap_or(ad.clone());
                kalan.push(goreli);
                continue;
            }
            let _ = tokio::fs::remove_file(d).await;
        }
        self.bos_klasorleri_sil(&dosyalar);
        if self.iptal_mi(is_id) {
            for d in &dosyalar {
                let _ = std::fs::remove_file(d);
            }
            self.bos_klasorleri_sil(&dosyalar);
            self.mesaj_sil(sohbet, dm).await;
            self.is_bitir(is_id, "iptal", t!("İptal edildi", "Cancelled"), None);
            return;
        }
        if hatalar.is_empty() {
            self.mesaj_sil(sohbet, dm).await;
            bilgi!("Telegram'a yüklendi: {baslik} ({adet} dosya, {})", boyut_yaz(toplam));
            self.is_bitir(is_id, "bitti", t!("Yüklendi", "Uploaded"), None);
        } else {
            let mut metin = tf!("⚠️ <b>{}</b>\nBazı dosyalar yüklenemedi:\n", "⚠️ <b>{}</b>\nSome files could not be uploaded:\n", kacis(&kisalt(baslik, 200)));
            for h in &hatalar {
                metin.push_str(&format!("• {}\n", kacis(&kisalt(h, 300))));
            }
            if !kalan.is_empty() {
                metin.push_str(t!("\nYüklenemeyenler telefonda kaldı (panel → Dosyalar).", "\nThe ones that failed stayed on the phone (panel → Files)."));
            }
            self.duzenle(sohbet, dm, &metin, None).await;
            self.is_bitir(is_id, "hata", t!("Hata", "Error"), Some(hatalar.join("; ")));
        }
    }

    /// İndirme klasörü içinde boş kalan alt klasörleri siler (torrent klasörleri).
    fn bos_klasorleri_sil(&self, dosyalar: &[PathBuf]) {
        let kok = self.indirici.klasor.canonicalize().unwrap_or_else(|_| self.indirici.klasor.clone());
        for d in dosyalar {
            let mut ust = d.parent().map(Path::to_path_buf);
            while let Some(u) = ust {
                let g = u.canonicalize().unwrap_or(u.clone());
                if g == kok || !g.starts_with(&kok) || std::fs::remove_dir(&g).is_err() {
                    break;
                }
                ust = u.parent().map(Path::to_path_buf);
            }
        }
    }

    async fn ffmpeg_bilgi(&self, dosya: &Path) -> (Option<u64>, Option<u32>, Option<u32>) {
        medya_bilgisi(&self.ffmpeg_metni(dosya).await)
    }

    /// Videodan küçük resim (320 px, JPEG).
    async fn kucuk_resim(&self, dosya: &Path, sure: Option<u64>, hedef: &Path) -> bool {
        let an = sure.map(|s| (s / 10).min(5)).unwrap_or(1);
        let mut k = Command::new(self.video.ffmpeg());
        k.args(["-hide_banner", "-loglevel", "error", "-y", "-ss"])
            .arg(an.to_string())
            .arg("-i")
            .arg(dosya)
            .args(["-frames:v", "1", "-vf", "scale='if(gt(iw,ih),320,-2)':'if(gt(iw,ih),-2,320)'", "-q:v", "5"])
            .arg(hedef)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        matches!(tokio::time::timeout(Duration::from_secs(30), k.status()).await, Ok(Ok(s)) if s.success())
            && std::fs::metadata(hedef).map(|m| m.len() > 0 && m.len() < 200 * 1024).unwrap_or(false)
    }

    /// Dosyayı gönderir; tek parça sınırını aşıyorsa parça parça. `dm`: ilerlemenin yazılacağı mesaj.
    async fn gonder(&self, is_id: &str, sohbet: i64, dm: Option<i64>, yanit: Option<i64>, dosya: &Path, aciklama: &str) -> Result<(), String> {
        let boyut = std::fs::metadata(dosya).map_err(|e| tf!("dosya okunamadı: {e}", "could not read the file: {e}"))?.len();
        if boyut <= tek_parca_siniri() {
            return self.yukle(sohbet, yanit, dosya, aciklama).await;
        }
        if boyut > BOLME_SINIRI {
            return Err(tf!("{}; en çok {} gönderilebilir", "{}; at most {} can be sent", boyut_yaz(boyut), boyut_yaz(BOLME_SINIRI)));
        }
        if bolunebilir_video(dosya) {
            let klasor = self.klasor.join("parca").join(is_id);
            let bolumler = self.videoyu_bol(is_id, sohbet, dm, dosya, boyut, &klasor).await;
            let sonuc = match bolumler {
                Ok(b) => Some(self.bolumleri_yukle(is_id, sohbet, dm, yanit, dosya, aciklama, b).await),
                Err(e) => {
                    uyari!("Video bölümlere ayrılamadı, parça parça gönderilecek: {e}");
                    None
                }
            };
            let _ = tokio::fs::remove_dir_all(&klasor).await;
            if self.iptal_mi(is_id) {
                return Err(t!("iptal edildi", "cancelled").into());
            }
            if let Some(s) = sonuc {
                return s;
            }
        }
        self.parcali_yukle(is_id, sohbet, dm, yanit, dosya, aciklama, boyut).await
    }

    /// Videoyu yeniden sıkıştırmadan, her biri tek başına oynayan MP4 bölümlerine ayırır.
    /// Kesimler anahtar karelerden yapıldığı için bölüm boyu biraz oynayabilir; sınırı aşan
    /// olursa daha kısa bölümlerle yeniden denenir. Asıl dosyaya dokunmaz.
    async fn videoyu_bol(&self, is_id: &str, sohbet: i64, dm: Option<i64>, dosya: &Path, boyut: u64, klasor: &Path) -> Result<Vec<PathBuf>, String> {
        let bilgi_ciktisi = self.ffmpeg_metni(dosya).await;
        let sure = medya_bilgisi(&bilgi_ciktisi).0.ok_or_else(|| t!("video süresi okunamadı", "could not read the video length").to_string())?;
        let ses: &[&str] = if ses_uyumlu(&bilgi_ciktisi) { &["-c:a", "copy"] } else { &["-c:a", "aac", "-b:a", "192k"] };
        let sinir = tek_parca_siniri();
        self.is_guncelle(is_id, |x| {
            x.durum = "yukleniyor".into();
            x.asama = t!("Video bölümlere ayrılıyor", "Splitting the video").into();
            x.inen = 0;
            x.toplam = boyut;
        });
        if let Some(m) = dm {
            let ad = dosya.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
            self.duzenle(sohbet, m, &tf!("✂️ <b>{}</b>\nVideo bölümlere ayrılıyor · {}", "✂️ <b>{}</b>\nSplitting the video · {}", kacis(&kisalt(&ad, 200)), boyut_yaz(boyut)), None).await;
        }
        for oran in [0.9, 0.7, 0.5] {
            let _ = tokio::fs::remove_dir_all(klasor).await;
            tokio::fs::create_dir_all(klasor).await.map_err(|e| tf!("parça klasörü açılamadı: {e}", "could not open the parts folder: {e}"))?;
            // Bölümler aynı anda diskte durur: videonun kendisi kadar (artı pay) boş yer gerekir.
            if let Some(d) = crate::web::disk_bilgisi(klasor) {
                if d.bos < boyut + boyut / 20 + 64 * 1024 * 1024 {
                    return Err(t!("bölümler için telefonda yer yok", "not enough space on the phone for the video parts").into());
                }
            }
            let mut k = Command::new(self.video.ffmpeg());
            k.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"])
                .arg(dosya)
                .args(["-map", "0:V:0", "-map", "0:a?", "-c:v", "copy"])
                .args(ses)
                .args(["-f", "segment", "-segment_time"])
                .arg(format!("{:.3}", bolum_suresi(sure, boyut, sinir, oran)))
                .args(["-segment_format", "mp4", "-segment_format_options", "movflags=+faststart", "-reset_timestamps", "1"])
                .arg(klasor.join("b%04d.mp4"))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .kill_on_drop(true);
            let calisan = tokio::time::timeout(Duration::from_secs(2 * 3600), k.output());
            tokio::pin!(calisan);
            let cikti = loop {
                tokio::select! {
                    c = &mut calisan => break c,
                    // İptalde döngüden çıkmak ffmpeg sürecini de durdurur (kill_on_drop).
                    _ = tokio::time::sleep(Duration::from_millis(500)) => {
                        if self.iptal_mi(is_id) {
                            return Err(t!("iptal edildi", "cancelled").into());
                        }
                    }
                }
            };
            let cikti = cikti.map_err(|_| t!("bölme çok uzun sürdü", "splitting took too long").to_string())?.map_err(|e| e.to_string())?;
            if !cikti.status.success() {
                return Err(kisalt(String::from_utf8_lossy(&cikti.stderr).trim(), 300));
            }
            let mut bolumler: Vec<PathBuf> = std::fs::read_dir(klasor).map_err(|e| e.to_string())?.filter_map(|g| g.ok().map(|g| g.path())).collect();
            bolumler.sort();
            let sigdi = bolumler.iter().all(|b| std::fs::metadata(b).map(|m| m.len() > 0 && m.len() <= sinir).unwrap_or(false));
            if !bolumler.is_empty() && sigdi {
                return Ok(bolumler);
            }
        }
        Err(t!("bölümler sınıra sığdırılamadı", "could not fit the parts under the limit").into())
    }

    /// Hazır video bölümlerini sırayla yükler; yüklenen bölüm hemen silinir.
    #[allow(clippy::too_many_arguments)]
    async fn bolumleri_yukle(&self, is_id: &str, sohbet: i64, dm: Option<i64>, yanit: Option<i64>, dosya: &Path, aciklama: &str, bolumler: Vec<PathBuf>) -> Result<(), String> {
        let adet = bolumler.len();
        // Dosya adı sınırı 255 bayt: bölüm numarasına yer kalsın.
        let mut kok = dosya.file_stem().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| "video".into());
        while kok.len() > 200 {
            kok.pop();
        }
        let toplam: u64 = bolumler.iter().filter_map(|b| std::fs::metadata(b).ok()).map(|m| m.len()).sum();
        let mut giden = 0;
        bilgi!("Telegram: {kok} {adet} video bölümü olarak gönderiliyor.");
        for (i, gecici) in bolumler.into_iter().enumerate() {
            if self.iptal_mi(is_id) {
                return Err(t!("iptal edildi", "cancelled").into());
            }
            let bolum = gecici.with_file_name(format!("{kok} ({}-{adet}).mp4", i + 1));
            tokio::fs::rename(&gecici, &bolum).await.map_err(|e| e.to_string())?;
            let boyut = std::fs::metadata(&bolum).map(|m| m.len()).unwrap_or(0);
            let asama = tf!("Telegram'a yükleniyor · bölüm {}/{adet}", "Uploading to Telegram · video {}/{adet}", i + 1);
            self.is_guncelle(is_id, |x| {
                x.durum = "yukleniyor".into();
                x.asama = asama.clone();
                x.inen = giden;
                x.toplam = toplam;
            });
            if let Some(m) = dm {
                self.duzenle(sohbet, m, &format!("⬆️ <b>{}</b>\n{asama} · {}", kacis(&kisalt(&kok, 200)), boyut_yaz(toplam)), None).await;
            }
            let acik = tf!("{}\n🎬 Bölüm {}/{adet}", "{}\n🎬 Part {}/{adet}", kisalt(aciklama, 800), i + 1);
            let sonuc = self.yukle(sohbet, yanit, &bolum, &acik).await;
            let _ = tokio::fs::remove_file(&bolum).await;
            sonuc.map_err(|e| tf!("bölüm {}/{adet}: {e}", "video {}/{adet}: {e}", i + 1))?;
            giden += boyut;
        }
        Ok(())
    }

    /// `ffmpeg -i` çıktısı (süre, boyut, ses türü buradan okunur).
    async fn ffmpeg_metni(&self, dosya: &Path) -> String {
        let mut k = Command::new(self.video.ffmpeg());
        k.arg("-hide_banner").arg("-i").arg(dosya).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).kill_on_drop(true);
        match tokio::time::timeout(Duration::from_secs(30), k.output()).await {
            Ok(Ok(c)) => String::from_utf8_lossy(&c.stderr).into_owned(),
            _ => String::new(),
        }
    }

    /// Büyük dosyayı parça parça yükler; diskte aynı anda yalnız bir parça bulunur. Asıl dosyaya dokunmaz.
    #[allow(clippy::too_many_arguments)]
    async fn parcali_yukle(&self, is_id: &str, sohbet: i64, dm: Option<i64>, yanit: Option<i64>, dosya: &Path, aciklama: &str, boyut: u64) -> Result<(), String> {
        let ad = dosya.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| "dosya".into());
        let plan = parca_plani(boyut, parca_boyutu().unwrap_or(PARCA));
        let adet = plan.len();
        let klasor = self.klasor.join("parca");
        tokio::fs::create_dir_all(&klasor).await.map_err(|e| tf!("parça klasörü açılamadı: {e}", "could not open the parts folder: {e}"))?;
        if let Some(d) = crate::web::disk_bilgisi(&klasor) {
            if d.bos < plan[0].1 + 64 * 1024 * 1024 {
                return Err(tf!("parça için telefonda yer yok ({} gerekiyor, {} boş)", "not enough space on the phone for the part ({} needed, {} free)", boyut_yaz(plan[0].1), boyut_yaz(d.bos)));
            }
        }
        bilgi!("Telegram: {ad} ({}) {adet} parçada gönderiliyor.", boyut_yaz(boyut));
        for (i, (bas, uz)) in plan.into_iter().enumerate() {
            if self.iptal_mi(is_id) {
                return Err(t!("iptal edildi", "cancelled").into());
            }
            let parca = klasor.join(parca_adi(&ad, i, adet));
            let (kaynak, hedef) = (dosya.to_path_buf(), parca.clone());
            let yazildi = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
                use std::io::{Read, Seek, SeekFrom};
                let mut f = std::fs::File::open(&kaynak)?;
                f.seek(SeekFrom::Start(bas))?;
                let mut h = std::fs::File::create(&hedef)?;
                if std::io::copy(&mut f.take(uz), &mut h)? != uz {
                    return Err(std::io::Error::other(t!("dosya beklenenden kısa", "file is shorter than expected")));
                }
                h.sync_all()
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()));
            if let Err(e) = yazildi {
                let _ = tokio::fs::remove_file(&parca).await;
                return Err(tf!("parça {}/{adet} yazılamadı: {e}", "could not write part {}/{adet}: {e}", i + 1));
            }
            let asama = tf!("Telegram'a yükleniyor · parça {}/{adet}", "Uploading to Telegram · part {}/{adet}", i + 1);
            self.is_guncelle(is_id, |x| {
                x.durum = "yukleniyor".into();
                x.asama = asama.clone();
                x.inen = bas;
                x.toplam = boyut;
            });
            if let Some(m) = dm {
                self.duzenle(sohbet, m, &format!("⬆️ <b>{}</b>\n{asama} · {}", kacis(&kisalt(&ad, 200)), boyut_yaz(boyut)), None).await;
            }
            let acik = tf!("{}\n📦 Parça {}/{adet} · hepsini indirip 7-Zip ile .001'i aç", "{}\n📦 Part {}/{adet} · download all parts and open .001 with 7-Zip", kisalt(aciklama, 800), i + 1);
            let sonuc = self.yukle(sohbet, yanit, &parca, &acik).await;
            let _ = tokio::fs::remove_file(&parca).await;
            sonuc.map_err(|e| tf!("parça {}/{adet}: {e}", "part {}/{adet}: {e}", i + 1))?;
        }
        Ok(())
    }

    /// Tek dosyayı yükler: mp4 → video (oynatılabilir), ses → müzik, diğerleri → belge.
    async fn yukle(&self, sohbet: i64, yanit: Option<i64>, dosya: &Path, aciklama: &str) -> Result<(), String> {
        let _izin = self.yukleme_sira.acquire().await.map_err(|e| e.to_string())?;
        let uzanti = dosya.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut g = json!({ "chat_id": sohbet, "caption": kisalt(aciklama, 1000) });
        if let Some(y) = yanit {
            g["reply_parameters"] = json!({ "message_id": y, "allow_sending_without_reply": true });
        }
        let uri = dosya_uri(dosya);
        let sure_siniri = Duration::from_secs(4 * 3600);
        let mut resim: Option<PathBuf> = None;
        let yontem = match uzanti.as_str() {
            "mp4" | "m4v" | "mov" => {
                let (sure, gen, yuk) = self.ffmpeg_bilgi(dosya).await;
                g["video"] = json!(uri);
                g["supports_streaming"] = json!(true);
                if let Some(s) = sure {
                    g["duration"] = json!(s);
                }
                if let (Some(w), Some(h)) = (gen, yuk) {
                    g["width"] = json!(w);
                    g["height"] = json!(h);
                }
                let r = self.klasor.join(format!("{}.jpg", yeni_id("k")));
                if self.kucuk_resim(dosya, sure, &r).await {
                    g["thumbnail"] = json!(dosya_uri(&r));
                    resim = Some(r);
                }
                "sendVideo"
            }
            "jpg" | "jpeg" | "png" | "webp" if std::fs::metadata(dosya).map(|m| m.len() <= 10 * 1024 * 1024).unwrap_or(false) => {
                g["photo"] = json!(uri);
                "sendPhoto"
            }
            "mp3" | "m4a" | "ogg" | "opus" | "flac" | "aac" | "wav" => {
                let (sure, _, _) = self.ffmpeg_bilgi(dosya).await;
                g["audio"] = json!(uri);
                if let Some(s) = sure {
                    g["duration"] = json!(s);
                }
                if let Some(ad) = dosya.file_stem() {
                    g["title"] = json!(kisalt(&ad.to_string_lossy(), 100));
                }
                "sendAudio"
            }
            _ => {
                g["document"] = json!(uri);
                "sendDocument"
            }
        };
        let mut sonuc = self.api_sureli(yontem, g.clone(), sure_siniri).await;
        if sonuc.is_err() && yontem != "sendDocument" {
            // Telegram video/ses olarak kabul etmezse belge olarak dene.
            uyari!("Telegram {yontem} olmadı ({}), belge olarak deneniyor.", sonuc.as_ref().err().cloned().unwrap_or_default());
            let mut b = json!({ "chat_id": sohbet, "caption": g["caption"], "document": uri });
            if let Some(r) = g.get("reply_parameters") {
                b["reply_parameters"] = r.clone();
            }
            sonuc = self.api_sureli("sendDocument", b, sure_siniri).await;
        }
        if let Some(r) = resim {
            let _ = std::fs::remove_file(r);
        }
        sonuc.map(|_| ())
    }
}

enum Calisma {
    Kapat,
    Yeniden,
    Hata(String),
    AyarHatasi(String),
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn parcalar() {
        assert_eq!(parca_plani(10, 4), vec![(0, 4), (4, 4), (8, 2)]);
        assert_eq!(parca_plani(8, 4), vec![(0, 4), (4, 4)]);
        assert!(parca_plani(0, 4).is_empty());
        let p = parca_plani(5 * 1024 * 1024 * 1024 + 7, PARCA);
        assert_eq!(p.len(), 3);
        assert_eq!(p.iter().map(|x| x.1).sum::<u64>(), 5 * 1024 * 1024 * 1024 + 7);
        assert!(p.iter().all(|x| x.1 <= EN_BUYUK));
        assert_eq!(parca_adi("film.mkv", 0, 3), "film.mkv.001");
        assert_eq!(parca_adi("a", 1233, 1500), "a.1234");
    }

    #[test]
    fn video_bolme_hesaplari() {
        assert!(bolunebilir_video(Path::new("a/Film.MKV")));
        assert!(!bolunebilir_video(Path::new("a/arsiv.zip")));
        // 5 GB, 100 dk, 2000 MB sınır → 3 bölüm
        let s = bolum_suresi(6000, 5 << 30, 2000 << 20, 0.9);
        assert!((s - 2000.0).abs() < 0.001);
        assert!(ses_uyumlu("  Stream #0:0: Video: h264\n  Stream #0:1(tur): Audio: aac (LC), 48000 Hz"));
        assert!(!ses_uyumlu("  Stream #0:1: Audio: aac\n  Stream #0:2: Audio: ac3, 48000 Hz"));
        assert!(ses_uyumlu("  Stream #0:0: Video: h264"));
    }

    #[test]
    fn link_bulma() {
        let l = linkleri_bul("bak: https://youtu.be/abc?si=1 ve (https://x.com/a/status/1), magnet:?xt=urn:btih:abcdef tekrar https://youtu.be/abc?si=1");
        assert_eq!(l, vec!["https://youtu.be/abc?si=1", "https://x.com/a/status/1", "magnet:?xt=urn:btih:abcdef"]);
        assert!(linkleri_bul("merhaba dünya").is_empty());
        assert!(linkleri_bul("javascript:alert(1) file:///etc/passwd").is_empty());
    }

    #[test]
    fn dogrudan_dosya() {
        assert!(dogrudan_dosya_mi("https://ornek.com/a/film.mkv?x=1"));
        assert!(dogrudan_dosya_mi("https://ornek.com/dosya.ZIP"));
        assert!(dogrudan_dosya_mi("magnet:?xt=urn:btih:abc"));
        assert!(dogrudan_dosya_mi("https://ornek.com/x.torrent"));
        assert!(!dogrudan_dosya_mi("https://www.youtube.com/watch?v=abc"));
        assert!(!dogrudan_dosya_mi("https://www.instagram.com/reel/abc/"));
        assert!(!dogrudan_dosya_mi("https://ornek.com/izle.m3u8"));
    }

    #[test]
    fn cerez_dosyasi() {
        let m = "# Netscape HTTP Cookie File
.instagram.com	TRUE	/	TRUE	1800000000	sessionid	abc
#HttpOnly_.www.instagram.com	TRUE	/	TRUE	0	ds_user_id	1
";
        let (adet, siteler) = cerez_dosyasi_ozet(m).unwrap();
        assert_eq!(adet, 2);
        assert_eq!(siteler, vec!["instagram.com".to_string()]);
        assert!(cerez_dosyasi_ozet("merhaba dünya").is_err());
    }

    #[test]
    fn uri_kodlama() {
        assert_eq!(dosya_uri(Path::new("/sdcard/Sunucu/a b [x].mp4")), "file:///sdcard/Sunucu/a%20b%20%5Bx%5D.mp4");
        assert_eq!(dosya_uri(Path::new("/s/ç.mp4")), "file:///s/%C3%A7.mp4");
    }

    #[test]
    fn anahtar_kontrolu() {
        assert!(anahtar_gecerli("123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw1"));
        assert!(!anahtar_gecerli("123456789"));
        assert!(!anahtar_gecerli("abc:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw1"));
        assert!(!anahtar_gecerli("123:kısa"));
    }

    #[test]
    fn ffmpeg_ciktisi() {
        let c = "Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'a.mp4':\n  Duration: 00:03:21.50, start: 0.000000, bitrate: 600 kb/s\n  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709, progressive), 1920x1080 [SAR 1:1 DAR 16:9], 500 kb/s, 25 fps\n  Stream #0:1[0x2](und): Audio: aac (LC)\n";
        assert_eq!(medya_bilgisi(c), (Some(202), Some(1920), Some(1080)));
        assert_eq!(medya_bilgisi("çöp"), (None, None, None));
    }

    #[test]
    fn ayar_dogrulama() {
        let d = tempfile::tempdir().unwrap();
        let (v, i) = sahte(d.path());
        let t = Telegram::yeni(d.path(), Some(d.path().to_path_buf()), vec![], d.path(), v, i, Default::default(), Default::default());
        assert!(t.ayar_degistir(true, "", "", "").is_err());
        assert!(t.ayar_degistir(false, "yanlis", "", "").is_err());
        assert!(t.ayar_degistir(false, "", "12a", "").is_err());
        assert!(t.ayar_degistir(false, "", "", "kısa").is_err());
        assert!(t.ayar_degistir(true, "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw1", "12345", "0123456789abcdef0123456789ABCDEF").is_ok());
        // Maskeli değer geri gelirse eski değer korunur.
        assert!(t.ayar_degistir(true, "123456789:••••", "", "0123••••").is_ok());
        let a: TgAyar = json_oku(&d.path().join("telegram/ayar.json"));
        assert_eq!(a.bot_anahtari, "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw1");
        assert_eq!(a.api_hash, "0123456789abcdef0123456789abcdef");
        let p = t.panel_bilgisi();
        assert_eq!(p["ayar"]["bot_anahtari"], "123456789:••••");
        assert!(!p.to_string().contains("AAHdq"));
    }

    fn sahte(d: &Path) -> (Video, Indirici) {
        let a = crate::ayar::IndirmeAyar { durum_klasoru: d.join("indirme"), klasor: d.join("ind"), ..Default::default() };
        (Video::yeni(&a, d), Indirici::yeni(&a))
    }
}
