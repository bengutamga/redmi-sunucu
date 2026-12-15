//! Web paneli ve dosya sunucusu (axum).

use crate::ayar::Ayar;
use crate::baglanti;
use crate::denetci::PaylasilanServisler;
use crate::gunluk;
use crate::pil::PaylasilanPil;
use crate::guncelleme::PaylasilanGuncelleme;
use crate::indirme::Indirici;
use crate::tailscale::PaylasilanUzak;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::io::AsyncWriteExt;

pub const SURUM: &str = env!("CARGO_PKG_VERSION");
const PANEL: &str = include_str!("panel.html");

#[derive(Clone)]
pub struct Durum {
    pub ayar: Arc<Ayar>,
    pub pil: PaylasilanPil,
    pub akim_ayari: crate::pil::AkimAyari,
    pub mesajlar: crate::mesaj::Mesajlar,
    pub ekran: crate::ekran::Ekran,
    pub beyin: crate::beyin::Beyin,
    pub servisler: PaylasilanServisler,
    pub uzak: PaylasilanUzak,
    pub guncelleme: PaylasilanGuncelleme,
    pub indirici: Indirici,
    pub video: crate::video::Video,
    pub telegram: crate::telegram::Telegram,
    pub kopru: crate::kopru::Kopru,
    pub rss: crate::rss::Rss,
    pub islemler: crate::islem::Islemler,
    pub bekci: crate::bekci::Bekci,
    pub onizleme: crate::onizleme::Onizleme,
    pub paylasimlar: crate::paylas::Paylasimlar,
    pub baslangic: Instant,
    pub dinleme: &'static str,
}

pub fn yonlendirici(durum: Durum) -> Router {
    let korumali = Router::new()
        .route("/", get(panel))
        .route("/api/durum", get(api_durum))
        .route("/api/dosyalar", get(api_dosyalar))
        .route("/api/indir", get(api_indir))
        .route("/api/ara", get(api_ara))
        .route("/api/kucuk", get(api_kucuk))
        .route("/api/paylasimlar", get(api_paylasimlar))
        .route("/api/paylas", post(api_paylas))
        .route("/api/paylas/sil", post(api_paylas_sil))
        .route(
            "/api/yukle",
            post(api_yukle).layer(DefaultBodyLimit::disable()),
        )
        .route("/api/klasor", post(api_klasor))
        .route("/api/sil", post(api_sil))
        .route("/api/islemler", get(api_islemler))
        .route("/api/islem/ac", post(api_islem_ac))
        .route("/api/islem/sikistir", post(api_islem_sikistir))
        .route("/api/islem/donustur", post(api_islem_donustur))
        .route("/api/islem/iptal", post(api_islem_iptal))
        .route("/api/islem/temizle", post(api_islem_temizle))
        .route("/api/islem/yukle", post(api_islem_yukle))
        .route("/api/bulut", get(api_bulut))
        .route("/api/bulut/hesap", get(api_bulut_hesap))
        .route("/api/bulut/google", post(api_bulut_google))
        .route("/api/bulut/bagla", post(api_bulut_bagla))
        .route("/api/bulut/kopar", post(api_bulut_kopar))
        .route("/api/bulut/klasor", post(api_bulut_klasor))
        .route("/api/uzak", get(api_uzak))
        .route("/api/guncelleme", get(api_guncelleme))
        .route("/api/guncelleme/kontrol", post(api_guncelleme_kontrol))
        .route("/api/guncelleme/kur", post(api_guncelleme_kur))
        .route("/api/yeniden-baslat", post(api_yeniden_baslat))
        .route("/api/indirmeler", get(api_indirmeler))
        .route("/api/indirmeler/ekle", post(api_indirme_ekle))
        .route(
            "/api/indirmeler/torrent",
            post(api_indirme_torrent).layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
        )
        .route("/api/indirmeler/iptal", post(api_indirme_iptal))
        .route("/api/indirmeler/duraklat", post(api_indirme_duraklat))
        .route("/api/indirmeler/devam", post(api_indirme_devam))
        .route("/api/indirmeler/temizle", post(api_indirme_temizle))
        .route("/api/indirmeler/dosyalar", get(api_indirme_dosyalar))
        .route("/api/indirmeler/sec", post(api_indirme_sec))
        .route("/api/video", get(api_video))
        .route("/api/video/bilgi", post(api_video_bilgi))
        .route("/api/video/indir", post(api_video_indir))
        .route("/api/video/iptal", post(api_video_iptal))
        .route("/api/video/temizle", post(api_video_temizle))
        .route("/api/video/guncelle", post(api_video_guncelle))
        .route("/api/telegram", get(api_telegram))
        .route("/api/telegram/ayar", post(api_telegram_ayar))
        .route("/api/telegram/sahip-sifirla", post(api_telegram_sahip_sifirla))
        .route("/api/telegram/cik", post(api_telegram_cik))
        .route("/api/telegram/gonder", post(api_telegram_gonder))
        .route(
            "/api/telegram/yukle",
            post(api_telegram_yukle).layer(DefaultBodyLimit::disable()),
        )
        .route("/api/telegram/iptal", post(api_telegram_iptal))
        .route("/api/telegram/temizle", post(api_telegram_temizle))
        .route("/api/kopru", get(api_kopru))
        .route("/api/rss", get(api_rss))
        .route("/api/rss/ekle", post(api_rss_ekle))
        .route("/api/rss/duzenle", post(api_rss_duzenle))
        .route("/api/rss/sil", post(api_rss_sil))
        .route("/api/rss/ayar", post(api_rss_ayar))
        .route("/api/rss/kontrol", post(api_rss_kontrol))
        .route("/api/rss/onizle", post(api_rss_onizle))
        .route("/api/kopru/ayar", post(api_kopru_ayar))
        .route("/api/kopru/cihaz", post(api_kopru_cihaz))
        .route("/api/kopru/cihaz-sil", post(api_kopru_cihaz_sil))
        .route("/api/kopru/reddet", post(api_kopru_reddet))
        .route("/api/kopru/kontrol", post(api_kopru_kontrol))
        .route("/api/gunluk", get(api_gunluk))
        .route("/api/sms", get(api_sms))
        .route("/api/bildirimler", get(api_bildirimler))
        .route("/api/pil/akim", post(api_pil_akim))
        .route("/api/bekci", get(api_bekci).post(api_bekci_ayarla))
        .route("/api/dil", post(api_dil))
        .route("/api/beyin", get(api_beyin).post(api_beyin_ayarla))
        .route("/api/beyin/anahtar", get(api_beyin_anahtar).post(api_beyin_anahtar_yenile))
        .route("/api/projeler", get(api_projeler))
        .route("/api/projeler/not", get(api_projeler_not))
        .route("/api/ekran", get(api_ekran))
        .route("/api/ekran/akis", get(api_ekran_akis))
        .route("/api/ekran/dokun", post(api_ekran_dokun))
        .route("/api/ekran/tus", post(api_ekran_tus))
        .route("/api/ekran/metin", post(api_ekran_metin))
        .route("/api/ekran/isik", post(api_ekran_isik))
        .route("/api/ekran/kapat", post(api_ekran_kapat))
        .route("/jmuxer.js", get(jmuxer_js))
        .route("/api/hata-raporu", get(api_hata_raporu))
        .layer(middleware::from_fn_with_state(durum.clone(), giris_kontrol));
    Router::new()
        .route("/saglik", get(|| async { "tamam" }))
        .route("/giris", get(giris_sayfasi).post(giris_yap))
        .route("/cikis", get(cikis_yap))
        .route("/p/{anahtar}", get(paylasim_indir))
        .merge(korumali)
        .with_state(durum)
}

// ---------- Giriş ----------

pub fn sabit_zamanli_esit(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn giris_gecerli(basliklar: &HeaderMap, kullanici: &str, sifre: &str) -> bool {
    let Some(deger) = basliklar.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some(kod) = deger.strip_prefix("Basic ") else {
        return false;
    };
    let Ok(cozulmus) = base64::engine::general_purpose::STANDARD.decode(kod.trim()) else {
        return false;
    };
    let beklenen = format!("{kullanici}:{sifre}");
    sabit_zamanli_esit(&cozulmus, beklenen.as_bytes())
}

/// Başka bir siteden tetiklenen isteği (CSRF) ayırt eder. Tarayıcı, değişiklik yapan
/// isteklerde Origin (yoksa Referer) gönderir; bu panelin kendi adresi olmalıdır.
/// İkisi de yoksa istek tarayıcıdan değildir (curl vb.), kabul edilir.
pub fn kaynak_gecerli(yontem: &axum::http::Method, basliklar: &HeaderMap) -> bool {
    use axum::http::Method;
    if matches!(*yontem, Method::GET | Method::HEAD | Method::OPTIONS) {
        return true;
    }
    let kaynak = basliklar.get(header::ORIGIN).or_else(|| basliklar.get(header::REFERER));
    let Some(k) = kaynak else {
        return true;
    };
    let Some(k) = k.to_str().ok() else {
        return false;
    };
    let Some(host) = basliklar.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some(sema_sonrasi) = k.strip_prefix("http://").or_else(|| k.strip_prefix("https://")) else {
        return false; // "null" ve benzerleri
    };
    let k_host = sema_sonrasi.split(['/', '?', '#']).next().unwrap_or("");
    !k_host.is_empty() && k_host.eq_ignore_ascii_case(host.trim())
}

async fn giris_kontrol(State(d): State<Durum>, istek: Request, sonraki: Next) -> Response {
    let basliklar = istek.headers();
    if giris_gecerli(basliklar, &d.ayar.kullanici, &d.ayar.sifre)
        || cerez_gecerli(basliklar, &d.ayar.kullanici, &d.ayar.sifre, simdi_sn())
    {
        if !kaynak_gecerli(istek.method(), basliklar) {
            uyari!("Başka siteden gelen istek reddedildi: {} {}", istek.method(), istek.uri().path());
            return (StatusCode::FORBIDDEN, t!("Bu istek panelin kendi sayfasından gelmeli", "This request must come from the panel's own page")).into_response();
        }
        return sonraki.run(istek).await;
    }
    if basliklar.contains_key(header::AUTHORIZATION) {
        uyari!("Hatalı giriş denemesi: {}", istek.uri().path());
        // Şifre denemelerini yavaşlat.
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    giris_iste(istek.method(), basliklar)
}

// ---------- Oturum çerezi ("Beni hatırla") ----------

const OTURUM_CEREZ: &str = "rs_oturum";
/// "Beni hatırla" işaretliyse çerez 180 gün kalır.
const HATIRLA_SN: u64 = 180 * 24 * 3600;
/// İşaretsizse çerez tarayıcı kapanınca silinir; imza da en çok 12 saat geçerli.
const KISA_OTURUM_SN: u64 = 12 * 3600;

fn simdi_sn() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|s| s.as_secs())
        .unwrap_or(0)
}

/// RFC 2104 HMAC-SHA256 (sha2 zaten bağımlılık).
fn hmac_sha256(anahtar: &[u8], veri: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut k = [0u8; 64];
    if anahtar.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(anahtar));
    } else {
        k[..anahtar.len()].copy_from_slice(anahtar);
    }
    let mut ic = Sha256::new();
    ic.update(k.map(|b| b ^ 0x36));
    ic.update(veri);
    let mut dis = Sha256::new();
    dis.update(k.map(|b| b ^ 0x5c));
    dis.update(ic.finalize());
    dis.finalize().into()
}

/// Oturum imzası kullanıcı adı ve şifreden türer: şifre değişince eski çerezler geçersiz olur.
fn oturum_imzasi(kullanici: &str, sifre: &str, bitis: u64) -> String {
    let anahtar = format!("redmi-sunucu/oturum/v1\0{kullanici}\0{sifre}");
    hmac_sha256(anahtar.as_bytes(), bitis.to_string().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn oturum_uret(kullanici: &str, sifre: &str, bitis: u64) -> String {
    format!("{bitis}.{}", oturum_imzasi(kullanici, sifre, bitis))
}

pub fn oturum_gecerli(deger: &str, kullanici: &str, sifre: &str, simdi: u64) -> bool {
    let Some((bitis, imza)) = deger.split_once('.') else {
        return false;
    };
    let Ok(bitis) = bitis.parse::<u64>() else {
        return false;
    };
    bitis > simdi && sabit_zamanli_esit(imza.as_bytes(), oturum_imzasi(kullanici, sifre, bitis).as_bytes())
}

fn cerez_degeri<'a>(basliklar: &'a HeaderMap, ad: &str) -> Option<&'a str> {
    basliklar
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == ad)
        .map(|(_, v)| v.trim())
}

pub fn cerez_gecerli(basliklar: &HeaderMap, kullanici: &str, sifre: &str, simdi: u64) -> bool {
    cerez_degeri(basliklar, OTURUM_CEREZ).is_some_and(|v| oturum_gecerli(v, kullanici, sifre, simdi))
}

/// Giriş yoksa: tarayıcıda sayfa açılıyorsa giriş sayfasına yönlendir; panelin kendi
/// isteklerine düz 401 dön (tarayıcının kendi şifre penceresi çıkmasın); curl gibi
/// tarayıcı dışı araçlar eskisi gibi Basic giriş ister.
fn giris_iste(yontem: &axum::http::Method, basliklar: &HeaderMap) -> Response {
    let mod_ = basliklar.get("sec-fetch-mode").and_then(|v| v.to_str().ok());
    match mod_ {
        Some("navigate") if *yontem == axum::http::Method::GET => {
            (StatusCode::SEE_OTHER, [(header::LOCATION, "/giris")]).into_response()
        }
        Some(_) => (StatusCode::UNAUTHORIZED, t!("Giriş gerekli", "Login required")).into_response(),
        None => (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Basic realm=\"Redmi Sunucu\", charset=\"UTF-8\"")],
            t!("Giriş gerekli", "Login required"),
        )
            .into_response(),
    }
}

fn giris_html(hata: Option<&str>) -> String {
    let hata = hata
        .map(|h| format!("<p class=\"hata\">{}</p>", html_kacis(h)))
        .unwrap_or_default();
    format!(
        r#"<!DOCTYPE html><html lang="{dil}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Redmi Sunucu</title><style>
*{{box-sizing:border-box}}body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#0f1115;color:#e7e9ee;font-family:system-ui,-apple-system,"Segoe UI",sans-serif}}
form{{width:min(340px,92vw);background:#171a21;border:1px solid #262b36;border-radius:14px;padding:26px}}
h1{{font-size:20px;margin:0 0 18px}}label{{display:block;font-size:13px;color:#9aa3b2;margin:12px 0 6px}}
input[type=text],input[type=password]{{width:100%;padding:11px 12px;border-radius:9px;border:1px solid #2c3240;background:#0f1115;color:inherit;font-size:15px}}
.kutu{{display:flex;align-items:center;gap:8px;margin:16px 0 18px;font-size:14px;color:#e7e9ee}}.kutu input{{width:18px;height:18px}}
button{{width:100%;padding:12px;border:0;border-radius:9px;background:#3b82f6;color:#fff;font-size:15px;font-weight:600;cursor:pointer}}
.hata{{background:#3a1d22;color:#ffb4b4;border-radius:8px;padding:9px 11px;font-size:14px;margin:0 0 6px}}
</style></head><body><form method="post" action="/giris"><h1>Redmi Sunucu</h1>{hata}
<label for="k">{kullanici}</label><input id="k" type="text" name="kullanici" autocomplete="username" autocapitalize="none" required autofocus>
<label for="s">{sifre}</label><input id="s" type="password" name="sifre" autocomplete="current-password" required>
<label class="kutu"><input type="checkbox" name="hatirla" value="1" checked>{hatirla}</label>
<button type="submit">{gir}</button></form>
<script>if(location.hash)document.forms[0].action="/giris"+location.hash</script></body></html>"#,
        dil = if crate::dil::en() { "en" } else { "tr" },
        kullanici = t!("Kullanıcı adı", "Username"),
        sifre = t!("Şifre", "Password"),
        hatirla = t!("Beni hatırla (180 gün)", "Remember me (180 days)"),
        gir = t!("Giriş yap", "Log in"),
    )
}

fn html_kacis(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

async fn giris_sayfasi(State(d): State<Durum>, basliklar: HeaderMap) -> Response {
    if cerez_gecerli(&basliklar, &d.ayar.kullanici, &d.ayar.sifre, simdi_sn()) {
        return (StatusCode::SEE_OTHER, [(header::LOCATION, "/")]).into_response();
    }
    (
        [(header::CACHE_CONTROL, "no-store")],
        Html(giris_html(None)),
    )
        .into_response()
}

#[derive(Deserialize)]
struct GirisFormu {
    kullanici: String,
    sifre: String,
    hatirla: Option<String>,
}

async fn giris_yap(
    State(d): State<Durum>,
    basliklar: HeaderMap,
    axum::Form(f): axum::Form<GirisFormu>,
) -> Response {
    if !kaynak_gecerli(&axum::http::Method::POST, &basliklar) {
        return (StatusCode::FORBIDDEN, t!("Bu istek panelin kendi sayfasından gelmeli", "This request must come from the panel's own page")).into_response();
    }
    let dogru = sabit_zamanli_esit(f.kullanici.as_bytes(), d.ayar.kullanici.as_bytes())
        & sabit_zamanli_esit(f.sifre.as_bytes(), d.ayar.sifre.as_bytes());
    if !dogru {
        uyari!("Hatalı giriş denemesi: /giris");
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        return (
            StatusCode::UNAUTHORIZED,
            [(header::CACHE_CONTROL, "no-store")],
            Html(giris_html(Some(t!("Kullanıcı adı ya da şifre yanlış", "Wrong username or password")))),
        )
            .into_response();
    }
    let hatirla = f.hatirla.is_some();
    let sure = if hatirla { HATIRLA_SN } else { KISA_OTURUM_SN };
    let deger = oturum_uret(&d.ayar.kullanici, &d.ayar.sifre, simdi_sn() + sure);
    let omur = if hatirla { format!("; Max-Age={HATIRLA_SN}") } else { String::new() };
    let cerez = format!("{OTURUM_CEREZ}={deger}; Path=/; HttpOnly; SameSite=Lax{omur}");
    (
        StatusCode::SEE_OTHER,
        [(header::LOCATION, "/".to_string()), (header::SET_COOKIE, cerez)],
    )
        .into_response()
}

async fn cikis_yap() -> Response {
    (
        StatusCode::SEE_OTHER,
        [
            (header::LOCATION, "/giris".to_string()),
            (header::SET_COOKIE, format!("{OTURUM_CEREZ}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0")),
        ],
    )
        .into_response()
}

// ---------- Hata yanıtı ----------

pub struct Hata(StatusCode, String);

impl IntoResponse for Hata {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "hata": self.1 }))).into_response()
    }
}

fn kotu(m: impl Into<String>) -> Hata {
    Hata(StatusCode::BAD_REQUEST, m.into())
}
fn bulunamadi(m: impl Into<String>) -> Hata {
    Hata(StatusCode::NOT_FOUND, m.into())
}
fn ic(m: impl std::fmt::Display) -> Hata {
    Hata(StatusCode::INTERNAL_SERVER_ERROR, m.to_string())
}

// ---------- Güvenli yol ----------

/// Kullanıcıdan gelen göreli yolu kök klasör içinde güvenli bir yola çevirir.
/// "..", mutlak yol ve kök dışına çıkan sembolik bağlar reddedilir.
pub fn guvenli_yol(kok: &Path, goreli: &str) -> Result<PathBuf, Hata> {
    if goreli.contains('\0') || goreli.contains('\\') {
        return Err(kotu(t!("geçersiz yol", "invalid path")));
    }
    let mut sonuc = kok.to_path_buf();
    for parca in Path::new(goreli.trim_start_matches('/')).components() {
        match parca {
            Component::Normal(p) => sonuc.push(p),
            Component::CurDir => {}
            _ => return Err(kotu(t!("geçersiz yol", "invalid path"))),
        }
    }
    // Var olan en derin üst klasörü bulup gerçek yolunun kök içinde olduğunu doğrula.
    let kok_gercek = kok.canonicalize().map_err(|e| ic(tf!("kök klasör okunamadı: {e}", "could not read the root folder: {e}")))?;
    let mut kontrol = sonuc.clone();
    while !kontrol.exists() {
        if !kontrol.pop() {
            return Err(kotu(t!("geçersiz yol", "invalid path")));
        }
    }
    let gercek = kontrol.canonicalize().map_err(ic)?;
    if !gercek.starts_with(&kok_gercek) {
        return Err(kotu(t!("kök klasör dışına çıkılamaz", "cannot go outside the root folder")));
    }
    Ok(sonuc)
}

fn dosya_adi_temizle(ad: &str) -> Option<String> {
    let ad = ad.rsplit(['/', '\\']).next()?.trim();
    if ad.is_empty() || ad == "." || ad == ".." || ad.contains('\0') {
        return None;
    }
    Some(ad.to_string())
}

// ---------- Panel ----------

async fn panel() -> impl IntoResponse {
    (
        [(header::CACHE_CONTROL, "no-store")],
        Html(PANEL.replace("{{SURUM}}", SURUM).replacen("<html lang=\"tr\">", &format!("<html lang=\"{}\">", crate::dil::kod()), 1)),
    )
}

#[derive(Serialize)]
pub struct Disk {
    pub toplam: u64,
    pub bos: u64,
}

pub fn disk_bilgisi(yol: &Path) -> Option<Disk> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c = CString::new(yol.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let blok = s.f_frsize as u64;
    Some(Disk {
        toplam: s.f_blocks as u64 * blok,
        bos: s.f_bavail as u64 * blok,
    })
}

fn sistem_acik_kalma() -> Option<u64> {
    std::fs::read_to_string("/proc/uptime")
        .ok()?
        .split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .map(|s| s as u64)
}

fn bellek() -> Option<(u64, u64)> {
    let m = std::fs::read_to_string("/proc/meminfo").ok()?;
    let al = |anahtar: &str| -> Option<u64> {
        m.lines()
            .find(|l| l.starts_with(anahtar))?
            .split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()
            .map(|kb| kb * 1024)
    };
    Some((al("MemTotal:")?, al("MemAvailable:")?))
}

async fn api_durum(State(d): State<Durum>) -> impl IntoResponse {
    let pil = d.pil.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let servisler = d.servisler.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let (bellek_toplam, bellek_bos) = bellek().unwrap_or((0, 0));
    let uzak = d.uzak.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Json(serde_json::json!({
        "uzak": uzak,
        "guncelleme": guncelleme_json(&d),
        "surum": SURUM,
        "dil": crate::dil::kod(),
        "dil_ayar": crate::dil::ayar_degeri(),
        "program_suresi": d.baslangic.elapsed().as_secs(),
        "sistem_suresi": sistem_acik_kalma(),
        "pil": pil,
        "disk": disk_bilgisi(&d.ayar.dosya_klasoru),
        "bellek": { "toplam": bellek_toplam, "bos": bellek_bos },
        "servisler": servisler,
        "adresler": baglanti::adresler(),
        "port": d.ayar.port,
        "dinleme": d.dinleme,
        "dosya_klasoru": d.ayar.dosya_klasoru.display().to_string(),
    }))
}

// ---------- Dosyalar ----------

#[derive(Deserialize)]
struct YolSorgu {
    #[serde(default)]
    yol: String,
}

#[derive(Serialize)]
struct Girdi {
    ad: String,
    klasor: bool,
    boyut: u64,
    degistirme: u64,
}

async fn api_dosyalar(State(d): State<Durum>, Query(q): Query<YolSorgu>) -> Result<impl IntoResponse, Hata> {
    let yol = guvenli_yol(&d.ayar.dosya_klasoru, &q.yol)?;
    let mut oku = tokio::fs::read_dir(&yol).await.map_err(|e| bulunamadi(tf!("klasör açılamadı: {e}", "could not open the folder: {e}")))?;
    let mut girdiler = Vec::new();
    while let Some(g) = oku.next_entry().await.map_err(ic)? {
        let Ok(m) = g.metadata().await else { continue };
        let ad = g.file_name().to_string_lossy().to_string();
        if ad.starts_with(".yukleniyor-") {
            continue;
        }
        girdiler.push(Girdi {
            ad,
            klasor: m.is_dir(),
            boyut: if m.is_dir() { 0 } else { m.len() },
            degistirme: m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0),
        });
    }
    girdiler.sort_by(|a, b| b.klasor.cmp(&a.klasor).then(a.ad.to_lowercase().cmp(&b.ad.to_lowercase())));
    Ok(Json(serde_json::json!({ "yol": q.yol, "girdiler": girdiler })))
}

fn yuzde_kodla(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

#[derive(Deserialize)]
struct IndirSorgu {
    #[serde(default)]
    yol: String,
    /// 1 ise tarayıcıda göster/oynat (inline), yoksa indir.
    #[serde(default)]
    gor: Option<u8>,
}

/// Dosya uzantısına göre içerik türü (tarayıcıda oynatma/gösterme için).
pub fn icerik_turu(ad: &str) -> &'static str {
    let uzanti = ad.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match uzanti.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "3gp" => "video/3gpp",
        "ts" => "video/mp2t",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "vtt" => "text/vtt; charset=utf-8",
        "txt" | "log" | "md" | "srt" | "toml" | "json" | "csv" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// "Range: bytes=..." başlığını çözer. Tek aralık desteklenir.
/// Ok(None): aralık yok ya da desteklenmiyor (tüm dosya gönderilir). Err: karşılanamaz (416).
pub fn aralik_coz(deger: Option<&str>, boyut: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some(d) = deger else { return Ok(None) };
    let Some(r) = d.trim().strip_prefix("bytes=") else { return Ok(None) };
    if r.contains(',') {
        return Ok(None);
    }
    let Some((a, b)) = r.split_once('-') else { return Ok(None) };
    let (a, b) = (a.trim(), b.trim());
    if boyut == 0 {
        return Err(());
    }
    let (bas, son) = if a.is_empty() {
        let n: u64 = b.parse().map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        (boyut.saturating_sub(n), boyut - 1)
    } else {
        let bas: u64 = a.parse().map_err(|_| ())?;
        let son = if b.is_empty() { boyut - 1 } else { b.parse::<u64>().map_err(|_| ())?.min(boyut - 1) };
        (bas, son)
    };
    if bas > son || bas >= boyut {
        return Err(());
    }
    Ok(Some((bas, son)))
}

async fn api_indir(State(d): State<Durum>, Query(q): Query<IndirSorgu>, basliklar: HeaderMap) -> Result<Response, Hata> {
    let yol = guvenli_yol(&d.ayar.dosya_klasoru, &q.yol)?;
    dosya_yaniti(&yol, q.gor == Some(1), &basliklar).await
}

/// Dosyayı (Range destekli) gönderir. `gor`: tarayıcıda göster/oynat.
async fn dosya_yaniti(yol: &Path, gor: bool, basliklar: &HeaderMap) -> Result<Response, Hata> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    let m = tokio::fs::metadata(&yol).await.map_err(|_| bulunamadi(t!("dosya yok", "no such file")))?;
    if m.is_dir() {
        return Err(kotu(t!("klasör indirilemez", "a folder cannot be downloaded")));
    }
    let boyut = m.len();
    let ad = yol.file_name().map(|a| a.to_string_lossy().to_string()).unwrap_or_default();
    let aralik = basliklar.get(header::RANGE).and_then(|v| v.to_str().ok());
    let secim = match aralik_coz(aralik, boyut) {
        Ok(s) => s,
        Err(()) => {
            let mut y = Response::new(Body::empty());
            *y.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
            y.headers_mut().insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes */{boyut}")).map_err(ic)?);
            return Ok(y);
        }
    };
    let mut dosya = tokio::fs::File::open(yol).await.map_err(ic)?;
    let (durum, uzunluk) = match secim {
        Some((bas, son)) => {
            dosya.seek(std::io::SeekFrom::Start(bas)).await.map_err(ic)?;
            (StatusCode::PARTIAL_CONTENT, son - bas + 1)
        }
        None => (StatusCode::OK, boyut),
    };
    let akis = tokio_util::io::ReaderStream::with_capacity(dosya.take(uzunluk), 64 * 1024);
    let mut yanit = Response::new(Body::from_stream(akis));
    *yanit.status_mut() = durum;
    let h = yanit.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(if gor { icerik_turu(&ad) } else { "application/octet-stream" }),
    );
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(uzunluk));
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    // Tarayıcı türü tahmin etmesin: .html/.svg gibi dosyalar hiçbir zaman sayfa olarak açılmaz
    // (icerik_turu listesinde yoklar, indirilirler).
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    if let Some((bas, son)) = secim {
        h.insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes {bas}-{son}/{boyut}")).map_err(ic)?);
    }
    let ascii: String = ad.chars().map(|c| if c.is_ascii_graphic() && c != '"' { c } else { '_' }).collect();
    if let Ok(v) = HeaderValue::from_str(&format!(
        "{}; filename=\"{ascii}\"; filename*=UTF-8''{}",
        if gor { "inline" } else { "attachment" },
        yuzde_kodla(&ad)
    )) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(yanit)
}

// ---------- Arama, küçük resim, paylaşım ----------

#[derive(Deserialize)]
struct AraSorgu {
    #[serde(default)]
    q: String,
    #[serde(default)]
    yol: String,
}

async fn api_ara(State(d): State<Durum>, Query(q): Query<AraSorgu>) -> Result<impl IntoResponse, Hata> {
    let sorgu = q.q.trim().to_string();
    if sorgu.chars().count() < 2 {
        return Err(kotu(t!("en az 2 harf yaz", "type at least 2 letters")));
    }
    let baslangic = guvenli_yol(&d.ayar.dosya_klasoru, &q.yol)?;
    let kok = d.ayar.dosya_klasoru.clone();
    let (sonuc, fazla) = tokio::task::spawn_blocking(move || crate::onizleme::ara(&kok, &baslangic, &sorgu)).await.map_err(ic)?;
    Ok(Json(serde_json::json!({ "sonuc": sonuc, "fazla": fazla })))
}

async fn api_kucuk(State(d): State<Durum>, Query(q): Query<YolSorgu>) -> Result<Response, Hata> {
    let yol = guvenli_yol(&d.ayar.dosya_klasoru, &q.yol)?;
    let v = d.onizleme.kucuk(&d.video.ffmpeg(), &yol).await.ok_or_else(|| bulunamadi(t!("önizleme yok", "no preview")))?;
    Ok((
        [(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=604800")],
        v,
    )
        .into_response())
}

async fn api_paylasimlar(State(d): State<Durum>) -> impl IntoResponse {
    let kok = &d.ayar.dosya_klasoru;
    let l: Vec<serde_json::Value> = d
        .paylasimlar
        .liste()
        .into_iter()
        .map(|p| {
            let var = kok.join(&p.yol).is_file();
            let mut v = serde_json::to_value(&p).unwrap_or_default();
            v["var"] = var.into();
            v
        })
        .collect();
    Json(serde_json::json!({ "liste": l }))
}

#[derive(Deserialize)]
struct PaylasIstek {
    yol: String,
    #[serde(default = "varsayilan_paylasim_saati")]
    saat: u64,
}

fn varsayilan_paylasim_saati() -> u64 {
    24
}

async fn api_paylas(State(d): State<Durum>, Json(i): Json<PaylasIstek>) -> Result<impl IntoResponse, Hata> {
    let p = islem_yolu(&d, &i.yol)?;
    if !p.is_file() {
        return Err(kotu(t!("yalnız dosya paylaşılabilir (klasörü önce zip yap)", "only files can be shared (zip the folder first)")));
    }
    let goreli = p.strip_prefix(&d.ayar.dosya_klasoru).map(|g| g.to_string_lossy().into_owned()).map_err(ic)?;
    Ok(Json(d.paylasimlar.ekle(&goreli, i.saat).map_err(kotu)?))
}

#[derive(Deserialize)]
struct PaylasSilIstek {
    anahtar: String,
}

async fn api_paylas_sil(State(d): State<Durum>, Json(i): Json<PaylasSilIstek>) -> Result<impl IntoResponse, Hata> {
    if !d.paylasimlar.sil(&i.anahtar) {
        return Err(bulunamadi(t!("böyle bir paylaşım yok", "no such share")));
    }
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct PaylasimSorgu {
    #[serde(default)]
    indir: Option<u8>,
}

/// Panel şifresi istemeyen, süreli paylaşım linki.
async fn paylasim_indir(State(d): State<Durum>, axum::extract::Path(anahtar): axum::extract::Path<String>, Query(q): Query<PaylasimSorgu>, basliklar: HeaderMap) -> Response {
    let gecersiz = || {
        (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            t!("<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Link geçersiz</title><p style=\"font:18px sans-serif;margin:40px\">Bu paylaşım linki geçersiz ya da süresi dolmuş.</p>", "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Invalid link</title><p style=\"font:18px sans-serif;margin:40px\">This share link is invalid or has expired.</p>"),
        )
            .into_response()
    };
    // Videoda tarayıcı parça parça ister; yalnız baştan başlayan istek indirme sayılır.
    let bastan = basliklar.get(header::RANGE).and_then(|v| v.to_str().ok()).is_none_or(|r| r.trim().starts_with("bytes=0-"));
    let Some(p) = d.paylasimlar.bul(&anahtar, bastan) else { return gecersiz() };
    let Ok(yol) = guvenli_yol(&d.ayar.dosya_klasoru, &p.yol) else { return gecersiz() };
    if !yol.is_file() {
        return gecersiz();
    }
    let ad = yol.file_name().map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
    let gor = q.indir != Some(1) && icerik_turu(&ad) != "application/octet-stream";
    let mut y = match dosya_yaniti(&yol, gor, &basliklar).await {
        Ok(y) => y,
        Err(h) => return h.into_response(),
    };
    let h = y.headers_mut();
    h.insert("x-robots-tag", HeaderValue::from_static("noindex"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    y
}

async fn api_yukle(
    State(d): State<Durum>,
    Query(q): Query<YolSorgu>,
    mut cok: Multipart,
) -> Result<impl IntoResponse, Hata> {
    let klasor = guvenli_yol(&d.ayar.dosya_klasoru, &q.yol)?;
    if !klasor.is_dir() {
        return Err(bulunamadi(t!("hedef klasör yok", "target folder does not exist")));
    }
    let mut kaydedilen = Vec::new();
    while let Some(mut alan) = cok.next_field().await.map_err(|e| kotu(tf!("yükleme okunamadı: {e}", "could not read the upload: {e}")))? {
        let Some(ad) = alan.file_name().and_then(dosya_adi_temizle) else { continue };
        let gecici = klasor.join(format!(".yukleniyor-{ad}"));
        let hedef = klasor.join(&ad);
        let mut f = tokio::fs::File::create(&gecici).await.map_err(ic)?;
        let mut boyut = 0u64;
        loop {
            match alan.chunk().await {
                Ok(Some(parca)) => {
                    boyut += parca.len() as u64;
                    if let Err(e) = f.write_all(&parca).await {
                        let _ = tokio::fs::remove_file(&gecici).await;
                        return Err(ic(tf!("yazılamadı: {e}", "could not write: {e}")));
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    let _ = tokio::fs::remove_file(&gecici).await;
                    return Err(kotu(tf!("yükleme yarıda kesildi: {e}", "upload was interrupted: {e}")));
                }
            }
        }
        f.flush().await.map_err(ic)?;
        drop(f);
        tokio::fs::rename(&gecici, &hedef).await.map_err(ic)?;
        bilgi!("Yüklendi: {} ({boyut} bayt)", hedef.display());
        kaydedilen.push(serde_json::json!({ "ad": ad, "boyut": boyut }));
    }
    if kaydedilen.is_empty() {
        return Err(kotu(t!("dosya gönderilmedi", "no file was sent")));
    }
    Ok(Json(serde_json::json!({ "kaydedilen": kaydedilen })))
}

#[derive(Deserialize)]
struct KlasorIstek {
    #[serde(default)]
    yol: String,
    ad: String,
}

async fn api_klasor(State(d): State<Durum>, Json(i): Json<KlasorIstek>) -> Result<impl IntoResponse, Hata> {
    let ust = guvenli_yol(&d.ayar.dosya_klasoru, &i.yol)?;
    let ad = dosya_adi_temizle(&i.ad).ok_or_else(|| kotu(t!("geçersiz klasör adı", "invalid folder name")))?;
    let yeni = ust.join(&ad);
    if yeni.exists() {
        return Err(kotu(t!("bu adda bir şey zaten var", "something with this name already exists")));
    }
    tokio::fs::create_dir(&yeni).await.map_err(ic)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct SilIstek {
    yol: String,
}

async fn api_sil(State(d): State<Durum>, Json(i): Json<SilIstek>) -> Result<impl IntoResponse, Hata> {
    let yol = guvenli_yol(&d.ayar.dosya_klasoru, &i.yol)?;
    let m = tokio::fs::symlink_metadata(&yol).await.map_err(|_| bulunamadi(t!("bulunamadı", "not found")))?;
    let kok = d.ayar.dosya_klasoru.canonicalize().map_err(ic)?;
    if yol.canonicalize().map(|g| g == kok).unwrap_or(false) {
        return Err(kotu(t!("kök klasör silinemez", "the root folder cannot be deleted")));
    }
    if m.is_dir() {
        tokio::fs::remove_dir_all(&yol).await.map_err(ic)?;
    } else {
        tokio::fs::remove_file(&yol).await.map_err(ic)?;
    }
    bilgi!("Silindi: {}", yol.display());
    Ok(Json(serde_json::json!({ "tamam": true })))
}

// ---------- Uzaktan erişim ----------

// ---------- Dosya işlemleri (arşiv, dönüştürme) ----------

async fn api_islemler(State(d): State<Durum>) -> impl IntoResponse {
    Json(serde_json::json!({ "liste": d.islemler.liste(), "yedizip": d.islemler.yedizip_var(), "ffmpeg": d.video.ffmpeg().is_file(), "bulut": d.islemler.bulut.bagli() }))
}

/// Dosya kökünün kendisi değil, içinde var olan bir öğe.
fn islem_yolu(d: &Durum, yol: &str) -> Result<PathBuf, Hata> {
    if yol.trim_matches('/').is_empty() {
        return Err(kotu(t!("bir dosya ya da klasör seç", "choose a file or folder")));
    }
    let p = guvenli_yol(&d.ayar.dosya_klasoru, yol)?;
    if !p.exists() {
        return Err(bulunamadi(t!("bulunamadı", "not found")));
    }
    Ok(p)
}

#[derive(Deserialize)]
struct IslemAcIstek {
    yol: String,
    #[serde(default)]
    sifre: Option<String>,
}

async fn api_islem_ac(State(d): State<Durum>, Json(i): Json<IslemAcIstek>) -> Result<impl IntoResponse, Hata> {
    let p = islem_yolu(&d, &i.yol)?;
    let id = d.islemler.ac(p, i.sifre.filter(|s| !s.is_empty())).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "id": id })))
}

#[derive(Deserialize)]
struct IslemSikistirIstek {
    yollar: Vec<String>,
    #[serde(default)]
    ad: String,
    #[serde(default)]
    tur: String,
}

async fn api_islem_sikistir(State(d): State<Durum>, Json(i): Json<IslemSikistirIstek>) -> Result<impl IntoResponse, Hata> {
    if i.yollar.is_empty() || i.yollar.len() > 1000 {
        return Err(kotu(t!("1 ile 1000 arasında öğe seç", "choose between 1 and 1000 items")));
    }
    let yollar = i.yollar.iter().map(|y| islem_yolu(&d, y)).collect::<Result<Vec<_>, _>>()?;
    let tur = if i.tur.is_empty() { "zip" } else { i.tur.as_str() };
    let id = d.islemler.sikistir(yollar, &i.ad, tur).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "id": id })))
}

#[derive(Deserialize)]
struct IslemDonusturIstek {
    yol: String,
    tur: String,
}

async fn api_islem_donustur(State(d): State<Durum>, Json(i): Json<IslemDonusturIstek>) -> Result<impl IntoResponse, Hata> {
    let p = islem_yolu(&d, &i.yol)?;
    let tur = crate::islem::Donusum::coz(&i.tur).ok_or_else(|| kotu(t!("tür: mp4, 720p ya da mp3", "type: mp4, 720p or mp3")))?;
    let id = d.islemler.donustur(p, tur).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "id": id })))
}

#[derive(Deserialize)]
struct IslemIdIstek {
    id: String,
}

async fn api_islem_iptal(State(d): State<Durum>, Json(i): Json<IslemIdIstek>) -> Result<impl IntoResponse, Hata> {
    if !d.islemler.iptal(&i.id) {
        return Err(bulunamadi(t!("süren böyle bir iş yok", "no such running job")));
    }
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_islem_temizle(State(d): State<Durum>) -> impl IntoResponse {
    d.islemler.temizle();
    Json(serde_json::json!({ "tamam": true }))
}

#[derive(Deserialize)]
struct IslemYukleIstek {
    yol: String,
    #[serde(default)]
    tasi: bool,
}

async fn api_islem_yukle(State(d): State<Durum>, Json(i): Json<IslemYukleIstek>) -> Result<impl IntoResponse, Hata> {
    let p = islem_yolu(&d, &i.yol)?;
    let id = d.islemler.yukle(p, i.tasi).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "id": id })))
}

// ---------- Bulut (rclone) ----------

async fn api_bulut(State(d): State<Durum>) -> impl IntoResponse {
    Json(d.islemler.bulut.durum().await)
}

async fn api_bulut_hesap(State(d): State<Durum>) -> Result<impl IntoResponse, Hata> {
    Ok(Json(d.islemler.bulut.hesap().await.map_err(kotu)?))
}

async fn api_bulut_google(State(d): State<Durum>) -> Result<impl IntoResponse, Hata> {
    let adres = d.islemler.bulut.google_baslat().await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "adres": adres })))
}

#[derive(Deserialize)]
struct BulutBaglaIstek {
    metin: String,
}

async fn api_bulut_bagla(State(d): State<Durum>, Json(i): Json<BulutBaglaIstek>) -> Result<impl IntoResponse, Hata> {
    if i.metin.len() > 64 * 1024 {
        return Err(kotu(t!("metin çok uzun", "text is too long")));
    }
    let tur = d.islemler.bulut.bagla(&i.metin).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tur": tur })))
}

async fn api_bulut_kopar(State(d): State<Durum>) -> impl IntoResponse {
    d.islemler.bulut.kopar().await;
    Json(serde_json::json!({ "tamam": true }))
}

#[derive(Deserialize)]
struct BulutKlasorIstek {
    klasor: String,
}

async fn api_bulut_klasor(State(d): State<Durum>, Json(i): Json<BulutKlasorIstek>) -> Result<impl IntoResponse, Hata> {
    d.islemler.bulut.klasor_ayarla(&i.klasor).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "klasor": d.islemler.bulut.klasor() })))
}

async fn api_uzak(State(d): State<Durum>) -> impl IntoResponse {
    Json(d.uzak.lock().unwrap_or_else(|e| e.into_inner()).clone())
}

// ---------- Güncelleme ----------

fn guncelleme_json(d: &Durum) -> serde_json::Value {
    serde_json::to_value(d.guncelleme.lock().unwrap_or_else(|e| e.into_inner()).clone()).unwrap_or_default()
}

async fn api_guncelleme(State(d): State<Durum>) -> impl IntoResponse {
    Json(guncelleme_json(&d))
}

async fn api_guncelleme_kontrol(State(d): State<Durum>) -> Result<impl IntoResponse, Hata> {
    crate::guncelleme::kontrol(&d.ayar.guncelleme, &d.guncelleme)
        .await
        .map_err(|e| Hata(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(guncelleme_json(&d)))
}

async fn api_guncelleme_kur(State(d): State<Durum>) -> Result<impl IntoResponse, Hata> {
    {
        let mut g = d.guncelleme.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(g.asama.as_str(), "indiriliyor" | "kuruluyor") {
            return Err(Hata(StatusCode::CONFLICT, t!("güncelleme zaten sürüyor", "an update is already running").into()));
        }
        g.asama = "indiriliyor".into();
        g.mesaj = Some(t!("Başlıyor...", "Starting...").into());
    }
    bilgi!("Panelden güncelleme başlatıldı.");
    tokio::spawn(crate::guncelleme::kur(d.ayar.guncelleme.clone(), d.guncelleme.clone()));
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_yeniden_baslat(State(d): State<Durum>) -> Result<impl IntoResponse, Hata> {
    let k = d.ayar.guncelleme.yeniden_baslat.clone();
    uyari!("Panelden yeniden başlatma istendi: {}", k.join(" "));
    // Yanıt tarayıcıya ulaşsın diye 2 sn sonra.
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        match tokio::process::Command::new(&k[0]).args(&k[1..]).status().await {
            Ok(st) if st.success() => bilgi!("Yeniden başlatma komutu çalıştı."),
            Ok(st) => hata!("Yeniden başlatma komutu başarısız: {st}"),
            Err(e) => hata!("Yeniden başlatma komutu çalıştırılamadı: {e}"),
        }
    });
    Ok(Json(serde_json::json!({ "tamam": true })))
}

// ---------- İndirme ----------

fn indirici_hazir(d: &Durum) -> Result<&Indirici, Hata> {
    if d.indirici.hazir() {
        Ok(&d.indirici)
    } else {
        let m = d.indirici.durum.lock().unwrap_or_else(|e| e.into_inner()).aciklama.clone();
        Err(Hata(StatusCode::SERVICE_UNAVAILABLE, tf!("indirici hazır değil: {m}", "downloader not ready: {m}")))
    }
}

fn rpc_hatasi(e: String) -> Hata {
    Hata(StatusCode::BAD_GATEWAY, e)
}

async fn api_indirmeler(State(d): State<Durum>) -> impl IntoResponse {
    let durum = d.indirici.durum.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let (liste, hata) = if d.indirici.hazir() {
        match d.indirici.liste().await {
            Ok(l) => (l, None),
            Err(e) => (Vec::new(), Some(e)),
        }
    } else {
        (Vec::new(), None)
    };
    Json(serde_json::json!({
        "durum": durum,
        "liste": liste,
        "hata": hata,
        "disk": disk_bilgisi(&d.indirici.klasor),
        "video": d.video.liste(),
        "video_durum": d.video.durum.lock().unwrap_or_else(|e| e.into_inner()).clone(),
    }))
}

// ---------- Video (yt-dlp) ----------

async fn api_video(State(d): State<Durum>) -> impl IntoResponse {
    Json(serde_json::json!({
        "durum": d.video.durum.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        "liste": d.video.liste(),
    }))
}

#[derive(Deserialize)]
struct VideoBilgiIstek {
    link: String,
}

async fn api_video_bilgi(State(d): State<Durum>, Json(i): Json<VideoBilgiIstek>) -> Result<impl IntoResponse, Hata> {
    let link = i.link.trim().to_string();
    let k = link.to_ascii_lowercase();
    if !crate::indirme::link_gecerli(&link) || !(k.starts_with("http://") || k.starts_with("https://")) {
        return Err(kotu(t!("geçersiz link: http ya da https olmalı", "invalid link: must be http or https")));
    }
    let kisa: String = link.chars().take(120).collect();
    bilgi!("Video bilgisi isteniyor: {kisa}");
    d.video.bilgi(&link).await.map(Json).map_err(|e| Hata(StatusCode::UNPROCESSABLE_ENTITY, e))
}

#[derive(Deserialize)]
struct VideoIndirIstek {
    anahtar: String,
    secenek: String,
    #[serde(default)]
    altyazi: bool,
}

async fn api_video_indir(State(d): State<Durum>, Json(i): Json<VideoIndirIstek>) -> Result<impl IntoResponse, Hata> {
    if d.indirici.durum.lock().unwrap_or_else(|e| e.into_inner()).alan_az {
        return Err(kotu(t!("boş alan az; önce yer aç", "low free space; free some space first")));
    }
    let id = d.video.indir(&i.anahtar, &i.secenek, i.altyazi).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "id": id })))
}

#[derive(Deserialize)]
struct VideoIdIstek {
    id: String,
}

async fn api_video_iptal(State(d): State<Durum>, Json(i): Json<VideoIdIstek>) -> Result<impl IntoResponse, Hata> {
    d.video.iptal(&i.id).map_err(bulunamadi)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_video_temizle(State(d): State<Durum>) -> impl IntoResponse {
    d.video.temizle();
    Json(serde_json::json!({ "tamam": true }))
}

// ---------- Telegram ----------

async fn api_telegram(State(d): State<Durum>) -> impl IntoResponse {
    Json(d.telegram.panel_bilgisi())
}

#[derive(Deserialize)]
struct TgAyarIstek {
    aktif: bool,
    #[serde(default)]
    bot_anahtari: String,
    #[serde(default)]
    api_id: String,
    #[serde(default)]
    api_hash: String,
}

async fn api_telegram_ayar(State(d): State<Durum>, Json(i): Json<TgAyarIstek>) -> Result<impl IntoResponse, Hata> {
    d.telegram.ayar_degistir(i.aktif, &i.bot_anahtari, &i.api_id, &i.api_hash).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_kopru(State(d): State<Durum>) -> impl IntoResponse {
    Json(d.kopru.panel_bilgisi().await)
}


// ---------- RSS ----------

async fn api_rss(State(d): State<Durum>) -> impl IntoResponse {
    Json(d.rss.panel_bilgisi())
}

#[derive(Deserialize)]
struct RssEkleIstek {
    url: String,
    #[serde(default)]
    ad: String,
    #[serde(default)]
    filtre: String,
    #[serde(default)]
    haric: String,
}

async fn api_rss_ekle(State(d): State<Durum>, Json(i): Json<RssEkleIstek>) -> Result<impl IntoResponse, Hata> {
    let (id, n) = d.rss.ekle(&i.url, &i.ad, &i.filtre, &i.haric).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "id": id, "oge_sayisi": n })))
}

#[derive(Deserialize)]
struct RssDuzenleIstek {
    id: String,
    ad: Option<String>,
    filtre: Option<String>,
    haric: Option<String>,
    aktif: Option<bool>,
}

async fn api_rss_duzenle(State(d): State<Durum>, Json(i): Json<RssDuzenleIstek>) -> Result<impl IntoResponse, Hata> {
    d.rss.duzenle(&i.id, i.ad.as_deref(), i.filtre.as_deref(), i.haric.as_deref(), i.aktif).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct RssSilIstek {
    id: String,
}

async fn api_rss_sil(State(d): State<Durum>, Json(i): Json<RssSilIstek>) -> Result<impl IntoResponse, Hata> {
    d.rss.sil(&i.id).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct RssAyarIstek {
    aralik_dk: Option<u32>,
    bildir: Option<bool>,
}

async fn api_rss_ayar(State(d): State<Durum>, Json(i): Json<RssAyarIstek>) -> Result<impl IntoResponse, Hata> {
    d.rss.ayar(i.aralik_dk, i.bildir).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_rss_kontrol(State(d): State<Durum>) -> impl IntoResponse {
    d.rss.simdi();
    Json(serde_json::json!({ "tamam": true }))
}

#[derive(Deserialize)]
struct RssOnizleIstek {
    url: String,
    #[serde(default)]
    filtre: String,
    #[serde(default)]
    haric: String,
}

/// Beslemeyi okuyup filtrenin hangi öğeleri seçeceğini gösterir (hiçbir şey indirmez).
async fn api_rss_onizle(Json(i): Json<RssOnizleIstek>) -> Result<impl IntoResponse, Hata> {
    let url = i.url.trim();
    let k = url.to_ascii_lowercase();
    if !(k.starts_with("http://") || k.starts_with("https://")) || !crate::indirme::link_gecerli(url) {
        return Err(kotu(t!("Besleme adresi http:// ya da https:// ile başlamalı.", "The feed address must start with http:// or https://.")));
    }
    let ogeler = crate::rss::besleme_oku(url).await.map_err(kotu)?;
    let l: Vec<serde_json::Value> = ogeler
        .iter()
        .take(100)
        .map(|o| serde_json::json!({ "baslik": o.baslik, "link": o.link, "eslesir": crate::rss::eslesir(&o.baslik, &i.filtre, &i.haric) }))
        .collect();
    Ok(Json(serde_json::json!({ "ogeler": l, "toplam": ogeler.len() })))
}

async fn api_kopru_ayar(State(d): State<Durum>, Json(i): Json<crate::kopru::SecenekIstek>) -> Result<impl IntoResponse, Hata> {
    d.kopru.secenek_degistir(i).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct KopruCihazIstek {
    id: String,
    #[serde(default)]
    ad: String,
}

async fn api_kopru_cihaz(State(d): State<Durum>, Json(i): Json<KopruCihazIstek>) -> Result<impl IntoResponse, Hata> {
    d.kopru.cihaz_ekle(&i.id, &i.ad).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_kopru_cihaz_sil(State(d): State<Durum>, Json(i): Json<KopruCihazIstek>) -> Result<impl IntoResponse, Hata> {
    d.kopru.cihaz_sil(&i.id).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_kopru_reddet(State(d): State<Durum>, Json(i): Json<KopruCihazIstek>) -> Result<impl IntoResponse, Hata> {
    d.kopru.istek_reddet(&i.id).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct SmsSorgu {
    #[serde(default)]
    sinir: Option<usize>,
}

async fn api_sms(State(d): State<Durum>, Query(q): Query<SmsSorgu>) -> Result<impl IntoResponse, Hata> {
    let l = d.mesajlar.sms(q.sinir.unwrap_or(100).min(1000)).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "sms": l })))
}

async fn api_bildirimler(State(d): State<Durum>) -> impl IntoResponse {
    d.mesajlar.bildirim_oku().await;
    let (l, hata) = d.mesajlar.bildirimler();
    Json(serde_json::json!({ "bildirimler": l, "hata": hata }))
}

#[derive(Deserialize)]
struct AkimIstek {
    ma: u32,
}

async fn api_pil_akim(State(d): State<Durum>, Json(i): Json<AkimIstek>) -> Result<impl IntoResponse, Hata> {
    d.akim_ayari.ayarla(i.ma).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_bekci(State(d): State<Durum>) -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-store")], Json(d.bekci.panel_bilgisi()))
}

async fn api_bekci_ayarla(State(d): State<Durum>, Json(a): Json<crate::bekci::BekciAyar>) -> Result<impl IntoResponse, Hata> {
    d.bekci.ayarla(a).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct DilIstek {
    dil: String,
}

async fn api_dil(Json(i): Json<DilIstek>) -> Result<impl IntoResponse, Hata> {
    crate::dil::degistir(&i.dil).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true, "dil": crate::dil::kod() })))
}

async fn api_beyin(State(d): State<Durum>) -> impl IntoResponse {
    Json(d.beyin.panel_bilgisi())
}

async fn api_beyin_ayarla(State(d): State<Durum>, Json(i): Json<crate::beyin::BeyinIstek>) -> Result<impl IntoResponse, Hata> {
    d.beyin.ayarla(i).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_beyin_anahtar(State(d): State<Durum>) -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-store")], Json(serde_json::json!({ "anahtar": d.beyin.secenek().anahtar })))
}

async fn api_beyin_anahtar_yenile(State(d): State<Durum>) -> Result<impl IntoResponse, Hata> {
    let a = d.beyin.anahtar_yenile().map_err(kotu)?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(serde_json::json!({ "anahtar": a }))))
}

async fn api_projeler(State(d): State<Durum>) -> Result<impl IntoResponse, Hata> {
    let kok = d.beyin.secenek().kok;
    let l = tokio::task::spawn_blocking(move || crate::projeler::tara(&kok)).await.map_err(ic)?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(l)))
}

#[derive(Deserialize)]
struct ProjeNotSorgu {
    #[serde(default)]
    yol: String,
    /// `[[Ad]]` bağlantısından gelen not adı (yol yerine).
    #[serde(default)]
    ad: String,
}

async fn api_projeler_not(State(d): State<Durum>, Query(q): Query<ProjeNotSorgu>) -> Result<impl IntoResponse, Hata> {
    let kok = d.beyin.secenek().kok;
    let (yol, metin) = tokio::task::spawn_blocking(move || {
        let yol = if q.yol.trim().is_empty() {
            crate::projeler::ada_gore_bul(&kok, &q.ad).ok_or_else(|| t!("Not bulunamadı.", "Note not found.").to_string())?
        } else {
            q.yol
        };
        crate::projeler::not_oku(&kok, &yol).map(|m| (yol, m))
    })
    .await
    .map_err(ic)?
    .map_err(kotu)?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(serde_json::json!({ "yol": yol, "metin": metin }))))
}

const JMUXER: &str = include_str!("jmuxer.min.js");

async fn jmuxer_js() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "max-age=86400")], JMUXER)
}

async fn api_ekran(State(d): State<Durum>) -> impl IntoResponse {
    Json(serde_json::json!({ "hazir": d.ekran.hazir(), "acik": d.ekran.acik(), "surum": crate::ekran::SCRCPY_SURUM }))
}

#[derive(Deserialize)]
struct EkranSorgu {
    #[serde(default)]
    boyut: Option<u32>,
    #[serde(default)]
    kbps: Option<u32>,
    #[serde(default)]
    fps: Option<u32>,
}

async fn api_ekran_akis(State(d): State<Durum>, Query(q): Query<EkranSorgu>) -> Result<Response, Hata> {
    let oku = d.ekran.baslat(q.boyut.unwrap_or(1024), q.kbps.unwrap_or(2000), q.fps.unwrap_or(30)).await.map_err(kotu)?;
    let mut yanit = Response::new(Body::from_stream(tokio_util::io::ReaderStream::with_capacity(oku, 64 * 1024)));
    let h = yanit.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("video/h264"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-accel-buffering", HeaderValue::from_static("no"));
    Ok(yanit)
}

#[derive(Deserialize)]
struct DokunIstek {
    eylem: String,
    x: i32,
    y: i32,
    g: u16,
    h: u16,
}

async fn api_ekran_dokun(State(d): State<Durum>, Json(i): Json<DokunIstek>) -> Result<impl IntoResponse, Hata> {
    use crate::ekran::Dokunma;
    let e = match i.eylem.as_str() {
        "bas" => Dokunma::Bas,
        "birak" => Dokunma::Birak,
        "kaydir" => Dokunma::Kaydir,
        _ => return Err(kotu(t!("eylem bas/birak/kaydir olmalı", "action must be bas/birak/kaydir"))),
    };
    d.ekran.gonder(&crate::ekran::dokunma_mesaji(e, i.x, i.y, i.g, i.h)).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct TusIstek {
    kod: u32,
}

async fn api_ekran_tus(State(d): State<Durum>, Json(i): Json<TusIstek>) -> Result<impl IntoResponse, Hata> {
    if i.kod > 400 {
        return Err(kotu(t!("tuş kodu hatalı", "wrong key code")));
    }
    d.ekran.gonder(&crate::ekran::tus_mesaji(i.kod)).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct MetinIstek {
    metin: String,
}

async fn api_ekran_metin(State(d): State<Durum>, Json(i): Json<MetinIstek>) -> Result<impl IntoResponse, Hata> {
    d.ekran.gonder(&crate::ekran::metin_mesaji(&i.metin)).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct IsikIstek {
    acik: bool,
}

async fn api_ekran_isik(State(d): State<Durum>, Json(i): Json<IsikIstek>) -> Result<impl IntoResponse, Hata> {
    d.ekran.gonder(&crate::ekran::ekran_isigi_mesaji(i.acik)).await.map_err(kotu)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_ekran_kapat(State(d): State<Durum>) -> impl IntoResponse {
    d.ekran.kapat();
    Json(serde_json::json!({ "tamam": true }))
}

async fn api_kopru_kontrol(State(d): State<Durum>) -> impl IntoResponse {
    d.kopru.simdi_kontrol();
    Json(serde_json::json!({ "tamam": true }))
}

async fn api_telegram_sahip_sifirla(State(d): State<Durum>) -> impl IntoResponse {
    d.telegram.sahip_sifirla();
    Json(serde_json::json!({ "tamam": true }))
}

#[derive(Deserialize)]
struct TgSohbetIstek {
    id: i64,
}

async fn api_telegram_cik(State(d): State<Durum>, Json(i): Json<TgSohbetIstek>) -> Result<impl IntoResponse, Hata> {
    d.telegram.gruptan_cik(i.id).await.map_err(|e| Hata(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct TgGonderIstek {
    yol: String,
    sohbet: i64,
}

async fn api_telegram_gonder(State(d): State<Durum>, Json(i): Json<TgGonderIstek>) -> Result<impl IntoResponse, Hata> {
    let yol = guvenli_yol(&d.ayar.dosya_klasoru, &i.yol)?;
    if !yol.is_file() {
        return Err(bulunamadi(t!("dosya bulunamadı", "file not found")));
    }
    let id = d.telegram.dosya_gonder(i.sohbet, yol, false).map_err(kotu)?;
    Ok(Json(serde_json::json!({ "id": id })))
}

#[derive(Deserialize)]
struct TgYukleSorgu {
    sohbet: i64,
}

/// Bilgisayardan seçilen dosyayı telefona geçici olarak alır, gruba gönderir, sonra siler.
async fn api_telegram_yukle(
    State(d): State<Durum>,
    Query(q): Query<TgYukleSorgu>,
    mut cok: Multipart,
) -> Result<impl IntoResponse, Hata> {
    let klasor = d.telegram.gecici_klasor();
    tokio::fs::create_dir_all(&klasor).await.map_err(ic)?;
    let mut isler = Vec::new();
    while let Some(mut alan) = cok.next_field().await.map_err(|e| kotu(tf!("yükleme okunamadı: {e}", "could not read the upload: {e}")))? {
        let Some(ad) = alan.file_name().and_then(dosya_adi_temizle) else { continue };
        let alt = klasor.join(format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        tokio::fs::create_dir_all(&alt).await.map_err(ic)?;
        let hedef = alt.join(&ad);
        let mut f = tokio::fs::File::create(&hedef).await.map_err(ic)?;
        let mut boyut = 0u64;
        let mut hata: Option<Hata> = None;
        loop {
            match alan.chunk().await {
                Ok(Some(parca)) => {
                    boyut += parca.len() as u64;
                    if boyut > crate::telegram::BOLME_SINIRI {
                        hata = Some(kotu(t!("Dosya 100 GB'tan büyük; gönderilemez.", "The file is larger than 100 GB; it cannot be sent.")));
                        break;
                    }
                    if let Err(e) = f.write_all(&parca).await {
                        hata = Some(ic(tf!("yazılamadı: {e}", "could not write: {e}")));
                        break;
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    hata = Some(kotu(tf!("yükleme yarıda kesildi: {e}", "upload was interrupted: {e}")));
                    break;
                }
            }
        }
        let _ = f.flush().await;
        drop(f);
        if let Some(h) = hata {
            let _ = tokio::fs::remove_dir_all(&alt).await;
            return Err(h);
        }
        match d.telegram.dosya_gonder(q.sohbet, hedef, true) {
            Ok(id) => isler.push(id),
            Err(e) => {
                let _ = tokio::fs::remove_dir_all(&alt).await;
                return Err(kotu(e));
            }
        }
    }
    if isler.is_empty() {
        return Err(kotu(t!("dosya gönderilmedi", "no file was sent")));
    }
    Ok(Json(serde_json::json!({ "isler": isler })))
}

#[derive(Deserialize)]
struct TgIptalIstek {
    id: String,
}

async fn api_telegram_iptal(State(d): State<Durum>, Json(i): Json<TgIptalIstek>) -> Result<impl IntoResponse, Hata> {
    d.telegram.iptal(&i.id).await.map_err(bulunamadi)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_telegram_temizle(State(d): State<Durum>) -> impl IntoResponse {
    d.telegram.isleri_temizle();
    Json(serde_json::json!({ "tamam": true }))
}

async fn api_video_guncelle(State(d): State<Durum>) -> Result<impl IntoResponse, Hata> {
    let m = d.video.guncelle().await.map_err(|e| Hata(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(serde_json::json!({ "mesaj": m })))
}

#[derive(Deserialize)]
struct EkleIstek {
    link: String,
    /// Torrent/magnet ise dosya listesi gelince duraklat; kullanıcı dosyaları seçsin.
    #[serde(default)]
    secerek: bool,
}

/// Seçerek indirmede aria2'ye verilecek seçenekler: magnet ve .torrent linkinde
/// asıl indirme duraklatılmış başlar (pause-metadata); .torrent yüklemesinde doğrudan pause.
fn secerek_secenek(secerek: bool, yukleme: bool) -> serde_json::Value {
    match (secerek, yukleme) {
        (false, _) => serde_json::json!({}),
        (true, false) => serde_json::json!({ "pause-metadata": "true" }),
        (true, true) => serde_json::json!({ "pause": "true" }),
    }
}

async fn api_indirme_ekle(State(d): State<Durum>, Json(i): Json<EkleIstek>) -> Result<impl IntoResponse, Hata> {
    let ind = indirici_hazir(&d)?;
    let link = i.link.trim().to_string();
    if !crate::indirme::link_gecerli(&link) {
        return Err(kotu(t!("geçersiz link: sadece http, https, ftp ve magnet linkleri", "invalid link: only http, https, ftp and magnet links")));
    }
    if d.indirici.durum.lock().unwrap_or_else(|e| e.into_inner()).alan_az {
        return Err(kotu(t!("boş alan az; önce yer aç", "low free space; free some space first")));
    }
    let gid = ind
        .rpc("aria2.addUri", vec![serde_json::json!([link]), secerek_secenek(i.secerek, false)])
        .await
        .map_err(rpc_hatasi)?;
    let kisa: String = link.chars().take(120).collect();
    bilgi!("İndirme eklendi: {kisa}");
    Ok(Json(serde_json::json!({ "gid": gid })))
}

#[derive(Deserialize, Default)]
struct TorrentSorgu {
    #[serde(default)]
    secerek: Option<String>,
}

async fn api_indirme_torrent(
    State(d): State<Durum>,
    Query(q): Query<TorrentSorgu>,
    mut cok: Multipart,
) -> Result<impl IntoResponse, Hata> {
    let secerek = q.secerek.as_deref() == Some("1");
    let ind = indirici_hazir(&d)?;
    let mut gidler = Vec::new();
    while let Some(alan) = cok.next_field().await.map_err(|e| kotu(tf!("yükleme okunamadı: {e}", "could not read the upload: {e}")))? {
        let ad = alan.file_name().unwrap_or("").to_string();
        let veri = alan.bytes().await.map_err(|e| kotu(tf!("yükleme okunamadı: {e}", "could not read the upload: {e}")))?;
        // .torrent dosyası bencode sözlüğüdür: 'd' ile başlar ve 'info' içerir.
        if veri.is_empty() || veri[0] != b'd' || !veri.windows(6).any(|w| w == b"4:info") {
            return Err(kotu(tf!("{ad} geçerli bir .torrent dosyası değil", "{ad} is not a valid .torrent file")));
        }
        let kod = base64::engine::general_purpose::STANDARD.encode(&veri);
        let gid = ind
            .rpc("aria2.addTorrent", vec![serde_json::json!(kod), serde_json::json!([]), secerek_secenek(secerek, true)])
            .await
            .map_err(rpc_hatasi)?;
        bilgi!("Torrent eklendi: {ad}");
        gidler.push(gid);
    }
    if gidler.is_empty() {
        return Err(kotu(t!("dosya gönderilmedi", "no file was sent")));
    }
    Ok(Json(serde_json::json!({ "gidler": gidler })))
}

#[derive(Deserialize)]
struct GidIstek {
    gid: String,
}

fn gid_gecerli(g: &str) -> Result<(), Hata> {
    if g.len() == 16 && g.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(kotu(t!("geçersiz indirme kimliği", "invalid download id")))
    }
}

async fn api_indirme_iptal(State(d): State<Durum>, Json(i): Json<GidIstek>) -> Result<impl IntoResponse, Hata> {
    gid_gecerli(&i.gid)?;
    indirici_hazir(&d)?.iptal(&i.gid).await.map_err(rpc_hatasi)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_indirme_duraklat(State(d): State<Durum>, Json(i): Json<GidIstek>) -> Result<impl IntoResponse, Hata> {
    gid_gecerli(&i.gid)?;
    indirici_hazir(&d)?
        .rpc("aria2.forcePause", vec![serde_json::json!(i.gid)])
        .await
        .map_err(rpc_hatasi)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_indirme_devam(State(d): State<Durum>, Json(i): Json<GidIstek>) -> Result<impl IntoResponse, Hata> {
    gid_gecerli(&i.gid)?;
    if d.indirici.durum.lock().unwrap_or_else(|e| e.into_inner()).alan_az {
        return Err(kotu(t!("boş alan az; önce yer aç", "low free space; free some space first")));
    }
    indirici_hazir(&d)?
        .rpc("aria2.unpause", vec![serde_json::json!(i.gid)])
        .await
        .map_err(rpc_hatasi)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

#[derive(Deserialize)]
struct GidSorgu {
    gid: String,
}

async fn api_indirme_dosyalar(State(d): State<Durum>, Query(q): Query<GidSorgu>) -> Result<impl IntoResponse, Hata> {
    gid_gecerli(&q.gid)?;
    let dosyalar = indirici_hazir(&d)?.torrent_dosyalari(&q.gid).await.map_err(rpc_hatasi)?;
    Ok(Json(serde_json::json!({ "dosyalar": dosyalar })))
}

#[derive(Deserialize)]
struct SecIstek {
    gid: String,
    dosyalar: Vec<u32>,
    #[serde(default)]
    baslat: bool,
}

async fn api_indirme_sec(State(d): State<Durum>, Json(i): Json<SecIstek>) -> Result<impl IntoResponse, Hata> {
    gid_gecerli(&i.gid)?;
    if i.baslat && d.indirici.durum.lock().unwrap_or_else(|e| e.into_inner()).alan_az {
        return Err(kotu(t!("boş alan az; önce yer aç", "low free space; free some space first")));
    }
    crate::indirme::secim_degeri(&i.dosyalar).map_err(kotu)?;
    indirici_hazir(&d)?.dosya_sec(&i.gid, &i.dosyalar, i.baslat).await.map_err(rpc_hatasi)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

async fn api_indirme_temizle(State(d): State<Durum>) -> Result<impl IntoResponse, Hata> {
    indirici_hazir(&d)?
        .rpc("aria2.purgeDownloadResult", vec![])
        .await
        .map_err(rpc_hatasi)?;
    Ok(Json(serde_json::json!({ "tamam": true })))
}

// ---------- Günlük ve hata raporu ----------

async fn api_gunluk() -> impl IntoResponse {
    Json(gunluk::son_satirlar(200))
}

fn android_ozellik(ad: &str) -> Option<String> {
    let c = std::process::Command::new("getprop").arg(ad).output().ok()?;
    let s = String::from_utf8_lossy(&c.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

pub fn hata_raporu_metni(d: &Durum) -> String {
    let pil = d.pil.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let servisler = d.servisler.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut r = String::new();
    let mut ekle = |s: String| {
        r.push_str(&s);
        r.push('\n');
    };
    ekle("=== REDMI SUNUCU HATA RAPORU ===".into());
    ekle(format!("Zaman: {}", gunluk::zaman_damgasi()));
    ekle(format!("Sürüm: {SURUM}"));
    ekle(format!("Program açık: {} sn, sistem açık: {:?} sn", d.baslangic.elapsed().as_secs(), sistem_acik_kalma()));
    for p in ["ro.product.model", "ro.build.version.release", "ro.build.display.id", "ro.product.cpu.abi"] {
        ekle(format!("{p}: {}", android_ozellik(p).unwrap_or_else(|| "-".into())));
    }
    ekle(format!(
        "Çekirdek: {}",
        std::fs::read_to_string("/proc/version").unwrap_or_default().trim()
    ));
    ekle(format!("Port: {} ({})", d.ayar.port, d.dinleme));
    ekle(format!("Dosya klasörü: {} (var: {})", d.ayar.dosya_klasoru.display(), d.ayar.dosya_klasoru.is_dir()));
    ekle(format!("Disk: {:?}", disk_bilgisi(&d.ayar.dosya_klasoru).map(|x| (x.toplam, x.bos))));
    ekle(format!("Pil ayarı: alt %{} üst %{} max {} °C aktif {}", d.ayar.pil.alt_sinir, d.ayar.pil.ust_sinir, d.ayar.pil.max_sicaklik, d.ayar.pil.aktif));
    ekle(format!("Pil durumu: {}", serde_json::to_string(&pil).unwrap_or_default()));
    ekle(format!("Servisler: {}", serde_json::to_string(&servisler).unwrap_or_default()));
    {
        let i = d.indirici.durum.lock().unwrap_or_else(|e| e.into_inner()).clone();
        ekle(format!(
            "İndirme: durum {} ({}) aria2 {:?} klasör {} alan az {} yeniden başlatma {}",
            i.durum, i.aciklama, i.surum, i.klasor, i.alan_az, i.yeniden_baslatma
        ));
    }
    {
        let v = d.video.durum.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let l = d.video.liste();
        ekle(format!(
            "Video: hazır {} ({}) yt-dlp {:?} iş {} (hata {})",
            v.hazir, v.aciklama, v.ytdlp_surum, l.len(), l.iter().filter(|x| x.durum == "hata").count()
        ));
    }
    {
        let t = d.telegram.panel_bilgisi();
        ekle(format!(
            "Telegram: {} ({}) bot @{} sahip {} grup {} iş {}",
            t["durum"]["durum"].as_str().unwrap_or(""),
            t["durum"]["aciklama"].as_str().unwrap_or(""),
            t["durum"]["kullanici_adi"].as_str().unwrap_or("-"),
            if t["sahip"].is_null() { "yok" } else { "var" },
            t["gruplar"].as_array().map(|a| a.len()).unwrap_or(0),
            t["isler"].as_array().map(|a| a.len()).unwrap_or(0),
        ));
    }
    {
        let g = d.guncelleme.lock().unwrap_or_else(|e| e.into_inner()).clone();
        ekle(format!(
            "Güncelleme: son {:?} yeni var {} aşama {} mesaj {:?} son kontrol {:?}",
            g.son, g.yeni_var, g.asama, g.mesaj, g.son_kontrol
        ));
    }
    {
        let u = d.uzak.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // Giriş linki rapora yazılmaz (rapor başkasıyla paylaşılabilir).
        ekle(format!(
            "Uzaktan erişim: aktif {} durum {} kip {} sürüm {:?} ip {:?} yeniden başlatma {} son hata {:?}",
            u.aktif, u.durum, u.kip, u.surum, u.ipler, u.yeniden_baslatma, u.son_hata
        ));
    }
    ekle(format!("Adresler: {}", serde_json::to_string(&baglanti::adresler()).unwrap_or_default()));
    ekle("--- Son günlük satırları ---".into());
    for s in gunluk::son_satirlar(80) {
        ekle(s);
    }
    r
}

async fn api_hata_raporu(State(d): State<Durum>) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        hata_raporu_metni(&d),
    )
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn guvenli_yol_kontrolleri() {
        let d = tempfile::tempdir().unwrap();
        let kok = d.path().join("kok");
        std::fs::create_dir_all(kok.join("a/b")).unwrap();
        assert!(guvenli_yol(&kok, "").is_ok());
        assert!(guvenli_yol(&kok, "a/b").is_ok());
        assert!(guvenli_yol(&kok, "/a/b").is_ok());
        assert!(guvenli_yol(&kok, "a/yeni.txt").is_ok());
        assert!(guvenli_yol(&kok, "../disari").is_err());
        assert!(guvenli_yol(&kok, "a/../../disari").is_err());
        assert!(guvenli_yol(&kok, "a\\..\\x").is_err());
        #[cfg(unix)]
        {
            std::fs::create_dir_all(d.path().join("gizli")).unwrap();
            std::os::unix::fs::symlink(d.path().join("gizli"), kok.join("bag")).unwrap();
            assert!(guvenli_yol(&kok, "bag").is_err());
            assert!(guvenli_yol(&kok, "bag/dosya").is_err());
        }
    }

    #[test]
    fn dosya_adi() {
        assert_eq!(dosya_adi_temizle("a/b/c.txt").as_deref(), Some("c.txt"));
        assert_eq!(dosya_adi_temizle("C:\\x\\y.jpg").as_deref(), Some("y.jpg"));
        assert_eq!(dosya_adi_temizle(".."), None);
        assert_eq!(dosya_adi_temizle("  "), None);
    }

    #[test]
    fn baska_siteden_istek() {
        use axum::http::Method;
        let b = |pairs: &[(&str, &str)]| {
            let mut h = HeaderMap::new();
            for (k, v) in pairs {
                h.insert(axum::http::HeaderName::from_bytes(k.as_bytes()).unwrap(), HeaderValue::from_str(v).unwrap());
            }
            h
        };
        let host = ("host", "192.168.1.11:8080");
        // Panelin kendisi
        assert!(kaynak_gecerli(&Method::POST, &b(&[host, ("origin", "http://192.168.1.11:8080")])));
        assert!(kaynak_gecerli(&Method::POST, &b(&[host, ("referer", "http://192.168.1.11:8080/")])));
        assert!(kaynak_gecerli(&Method::POST, &b(&[("host", "[fd7a::1]:8080"), ("origin", "http://[FD7A::1]:8080")])));
        // Tarayıcı dışı (curl): ne Origin ne Referer
        assert!(kaynak_gecerli(&Method::POST, &b(&[host])));
        // Okuma her zaman serbest
        assert!(kaynak_gecerli(&Method::GET, &b(&[host, ("origin", "https://kotu.example")])));
        // Başka site
        assert!(!kaynak_gecerli(&Method::POST, &b(&[host, ("origin", "https://kotu.example")])));
        assert!(!kaynak_gecerli(&Method::POST, &b(&[host, ("origin", "http://192.168.1.11:8080.kotu.example")])));
        assert!(!kaynak_gecerli(&Method::POST, &b(&[host, ("referer", "http://kotu.example/192.168.1.11:8080")])));
        assert!(!kaynak_gecerli(&Method::POST, &b(&[host, ("origin", "null")])));
        assert!(!kaynak_gecerli(&Method::POST, &b(&[("origin", "http://192.168.1.11:8080")])));
    }

    #[test]
    fn giris() {
        let mut h = HeaderMap::new();
        assert!(!giris_gecerli(&h, "admin", "x"));
        let kod = base64::engine::general_purpose::STANDARD.encode("admin:gizli");
        h.insert(header::AUTHORIZATION, format!("Basic {kod}").parse().unwrap());
        assert!(giris_gecerli(&h, "admin", "gizli"));
        assert!(!giris_gecerli(&h, "admin", "gizlii"));
    }

    #[test]
    fn oturum_cerezi() {
        let simdi = 1_000_000;
        let d = oturum_uret("admin", "gizli", simdi + 60);
        assert!(oturum_gecerli(&d, "admin", "gizli", simdi));
        // Süresi dolmuş
        assert!(!oturum_gecerli(&d, "admin", "gizli", simdi + 61));
        // Şifre değişmiş
        assert!(!oturum_gecerli(&d, "admin", "yeni", simdi));
        // Bitiş elle uzatılmış (imza tutmaz)
        let imza = d.split_once('.').unwrap().1;
        assert!(!oturum_gecerli(&format!("{}.{imza}", simdi + 999_999), "admin", "gizli", simdi));
        assert!(!oturum_gecerli("bozuk", "admin", "gizli", simdi));
        assert!(!oturum_gecerli("", "admin", "gizli", simdi));
        // Çerez başlığından okuma
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, format!("a=b; rs_oturum={d}; c=d").parse().unwrap());
        assert!(cerez_gecerli(&h, "admin", "gizli", simdi));
        let mut h2 = HeaderMap::new();
        h2.insert(header::COOKIE, "rs_oturumx=1".parse().unwrap());
        assert!(!cerez_gecerli(&h2, "admin", "gizli", simdi));
    }

    #[test]
    fn hmac_bilinen_deger() {
        // RFC 4231, test 2
        let h = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        let hex: String = h.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }

    #[test]
    fn girissiz_istek_yaniti() {
        use axum::http::Method;
        let mut gez = HeaderMap::new();
        gez.insert("sec-fetch-mode", "navigate".parse().unwrap());
        let r = giris_iste(&Method::GET, &gez);
        assert_eq!(r.status(), StatusCode::SEE_OTHER);
        assert_eq!(r.headers()[header::LOCATION], "/giris");
        let mut fetch = HeaderMap::new();
        fetch.insert("sec-fetch-mode", "cors".parse().unwrap());
        let r = giris_iste(&Method::GET, &fetch);
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        assert!(!r.headers().contains_key(header::WWW_AUTHENTICATE));
        let r = giris_iste(&Method::GET, &HeaderMap::new());
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        assert!(r.headers().contains_key(header::WWW_AUTHENTICATE));
    }

    #[test]
    fn aralik() {
        assert_eq!(aralik_coz(None, 100), Ok(None));
        assert_eq!(aralik_coz(Some("bytes=0-9"), 100), Ok(Some((0, 9))));
        assert_eq!(aralik_coz(Some("bytes=90-"), 100), Ok(Some((90, 99))));
        assert_eq!(aralik_coz(Some("bytes=-10"), 100), Ok(Some((90, 99))));
        assert_eq!(aralik_coz(Some("bytes=50-500"), 100), Ok(Some((50, 99))));
        assert_eq!(aralik_coz(Some("bytes=100-"), 100), Err(()));
        assert_eq!(aralik_coz(Some("bytes=20-10"), 100), Err(()));
        assert_eq!(aralik_coz(Some("bytes=0-1,5-6"), 100), Ok(None));
        assert_eq!(aralik_coz(Some("satirlar=0-1"), 100), Ok(None));
        assert_eq!(aralik_coz(Some("bytes=0-"), 0), Err(()));
        assert_eq!(icerik_turu("Film.MP4"), "video/mp4");
        assert_eq!(icerik_turu("a.exe"), "application/octet-stream");
    }

    #[test]
    fn kodlama() {
        assert_eq!(yuzde_kodla("ğ a.txt"), "%C4%9F%20a.txt");
    }
}
