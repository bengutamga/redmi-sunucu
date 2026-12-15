//! Projeler sekmesi: Beyin kasasındaki proje kartlarını okur.
//!
//! Proje kartı, ön bilgisinde (`---` arası) `tur: proje-karti` satırı olan bir `.md` dosyasıdır.
//! Yalnız okuma yapılır; gizli klasörlere (`.obsidian`, `.cop` …) girilmez, kasanın dışına çıkılmaz.

use serde::Serialize;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

/// Taramada okunan en büyük kart dosyası.
const KART_SINIRI: u64 = 64 * 1024;
/// Not penceresinde gösterilen en büyük dosya.
const NOT_SINIRI: u64 = 512 * 1024;
/// Klasör derinliği ve dosya sayısı sınırı (kasa çok büyürse tarama uzamasın).
const EN_DERIN: usize = 8;
const EN_COK_DOSYA: usize = 20_000;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Proje {
    /// Kartın kasadaki yolu.
    pub yol: String,
    pub ad: String,
    pub platform: String,
    pub durum: String,
    pub surum: String,
    pub ozet: String,
    pub sirada: String,
    pub github: String,
    pub indir: String,
    /// Projenin ayrıntılı notunun kasadaki yolu (kartta `not: "[[Ad]]"` varsa ve bulunduysa).
    pub not_yol: Option<String>,
    pub guncellendi: String,
}

#[derive(Debug, Default, Serialize)]
pub struct ProjeListesi {
    pub kasa_var: bool,
    pub projeler: Vec<Proje>,
    /// "Claude'suz rehber" notunun yolu (Devret düğmesi açar).
    pub rehber_yol: Option<String>,
}

/// Dosyanın başındaki `---` ile çevrili ön bilgiyi okur. Yoksa `None`.
/// Yalnız düz `anahtar: değer` satırları alınır; liste ve iç içe değerler atlanır.
pub fn on_bilgi(metin: &str) -> Option<HashMap<String, String>> {
    let metin = metin.trim_start_matches('\u{feff}');
    let mut satirlar = metin.lines();
    if satirlar.next()?.trim_end() != "---" {
        return None;
    }
    let mut harita = HashMap::new();
    for satir in satirlar {
        let satir = satir.trim_end();
        if satir == "---" || satir == "..." {
            return Some(harita);
        }
        if satir.is_empty() || satir.starts_with([' ', '\t', '-', '#']) {
            continue;
        }
        if let Some((a, d)) = satir.split_once(':') {
            let a = a.trim();
            if a.is_empty() || a.contains(' ') {
                continue;
            }
            harita.insert(a.to_string(), tirnak_coz(d.trim()));
        }
    }
    None
}

fn tirnak_coz(d: &str) -> String {
    if d.len() >= 2 && d.starts_with('"') && d.ends_with('"') {
        let ic = &d[1..d.len() - 1];
        let mut s = String::with_capacity(ic.len());
        let mut kacis = false;
        for c in ic.chars() {
            if kacis {
                s.push(match c {
                    'n' => '\n',
                    't' => '\t',
                    c => c,
                });
                kacis = false;
            } else if c == '\\' {
                kacis = true;
            } else {
                s.push(c);
            }
        }
        s
    } else if d.len() >= 2 && d.starts_with('\'') && d.ends_with('\'') {
        d[1..d.len() - 1].replace("''", "'")
    } else {
        // Tırnaksız değerde " #" sonrası yorumdur.
        match d.find(" #") {
            Some(i) => d[..i].trim_end().to_string(),
            None => d.to_string(),
        }
    }
}

/// `[[Ad]]`, `[[Ad|Görünen]]`, `[[klasör/Ad#Başlık]]` → `Ad`.
pub fn baglanti_hedefi(d: &str) -> Option<String> {
    let d = d.trim();
    let ic = d.strip_prefix("[[")?.split("]]").next()?;
    let ic = ic.split('|').next()?.split('#').next()?.trim();
    let ad = ic.rsplit('/').next()?.trim().trim_end_matches(".md");
    (!ad.is_empty()).then(|| ad.to_string())
}

/// Ön bilgiyi atıp notun gövdesini verir.
pub fn govde(metin: &str) -> &str {
    let m = metin.trim_start_matches('\u{feff}');
    if !m.starts_with("---") {
        return m;
    }
    // İlk satırdan sonraki ilk "---" satırını bul.
    let mut konum = match m.find('\n') {
        Some(i) => i + 1,
        None => return m,
    };
    while konum < m.len() {
        let son = m[konum..].find('\n').map(|i| konum + i + 1).unwrap_or(m.len());
        let satir = m[konum..son].trim_end();
        if satir == "---" || satir == "..." {
            return m[son..].trim_start_matches(['\r', '\n']);
        }
        konum = son;
    }
    m
}

fn gizli(ad: &str) -> bool {
    ad.starts_with('.')
}

fn goreli(kok: &Path, p: &Path) -> String {
    p.strip_prefix(kok).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// Kasayı tarar: `.md` dosyalarının adlarını (bağlantı çözmek için) ve proje kartlarını toplar.
pub fn tara(kok: &Path) -> ProjeListesi {
    let mut liste = ProjeListesi { kasa_var: kok.is_dir(), ..Default::default() };
    if !liste.kasa_var {
        return liste;
    }
    // ad (küçük harf, uzantısız) → göreli yol; aynı ad birden çoksa en kısa yol kazanır.
    let mut adlar: HashMap<String, String> = HashMap::new();
    let mut kartlar: Vec<(Proje, String)> = Vec::new();
    let mut sayac = 0usize;
    let mut yigin: Vec<(PathBuf, usize)> = vec![(kok.to_path_buf(), 0)];
    while let Some((klasor, derinlik)) = yigin.pop() {
        let Ok(okuyucu) = std::fs::read_dir(&klasor) else { continue };
        for g in okuyucu.flatten() {
            sayac += 1;
            if sayac > EN_COK_DOSYA {
                break;
            }
            let ad = g.file_name().to_string_lossy().to_string();
            if gizli(&ad) {
                continue;
            }
            let Ok(tur) = g.file_type() else { continue };
            if tur.is_symlink() {
                continue;
            }
            let yol = g.path();
            if tur.is_dir() {
                if derinlik + 1 < EN_DERIN {
                    yigin.push((yol, derinlik + 1));
                }
                continue;
            }
            let Some(kok_ad) = ad.strip_suffix(".md") else { continue };
            let gor = goreli(kok, &yol);
            let anahtar = kok_ad.to_lowercase();
            match adlar.get(&anahtar) {
                Some(eski) if eski.len() <= gor.len() => {}
                _ => {
                    adlar.insert(anahtar, gor.clone());
                }
            }
            if g.metadata().map(|m| m.len() > KART_SINIRI).unwrap_or(true) {
                continue;
            }
            let Ok(metin) = std::fs::read_to_string(&yol) else { continue };
            let Some(on) = on_bilgi(&metin) else { continue };
            if on.get("tur").map(|t| t.trim()) != Some("proje-karti") {
                continue;
            }
            let al = |a: &str| on.get(a).cloned().unwrap_or_default();
            let mut ad_ = al("ad");
            if ad_.is_empty() {
                ad_ = kok_ad.trim_end_matches("-Kart").to_string();
            }
            let p = Proje {
                yol: gor,
                ad: ad_,
                platform: al("platform"),
                durum: al("durum"),
                surum: al("surum"),
                ozet: al("ozet"),
                sirada: al("sirada"),
                github: guvenli_link(&al("github")),
                indir: guvenli_link(&al("indir")),
                not_yol: None,
                guncellendi: al("guncellendi"),
            };
            kartlar.push((p, al("not")));
        }
    }
    for (mut p, not) in kartlar {
        p.not_yol = baglanti_hedefi(&not).and_then(|h| adlar.get(&h.to_lowercase()).cloned());
        liste.projeler.push(p);
    }
    liste.projeler.sort_by_cached_key(|p| crate::kasa::katla(&p.ad));
    liste.rehber_yol = adlar.get("claudesuz-rehber").cloned();
    liste
}

/// Yalnız http(s) bağlantıları geçer (panelde `javascript:` gibi adresler açılmasın).
fn guvenli_link(s: &str) -> String {
    let s = s.trim();
    if s.starts_with("https://") || s.starts_with("http://") {
        s.to_string()
    } else {
        String::new()
    }
}

/// Kasadaki bir notu okur: yalnız `.md`, gizli klasör yok, `..` ve mutlak yol yok, sembolik bağ yok.
pub fn not_oku(kok: &Path, goreli_yol: &str) -> Result<String, String> {
    let temiz = goreli_yol.trim().replace('\\', "/");
    let temiz = temiz.trim_matches('/');
    if !temiz.ends_with(".md") {
        return Err(t!("Yalnız .md notları açılır.", "Only .md notes can be opened.").into());
    }
    let mut yol = kok.to_path_buf();
    for p in Path::new(temiz).components() {
        match p {
            Component::Normal(ad) => {
                let ad = ad.to_string_lossy();
                if gizli(&ad) {
                    return Err(t!("Gizli klasör açılmaz.", "Hidden folders cannot be opened.").into());
                }
                yol.push(ad.as_ref());
                if std::fs::symlink_metadata(&yol).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                    return Err(t!("Sembolik bağ izlenmez.", "Symbolic links are not followed.").into());
                }
            }
            Component::CurDir => {}
            _ => return Err(t!("Geçersiz yol.", "Invalid path.").into()),
        }
    }
    let m = std::fs::metadata(&yol).map_err(|_| t!("Not bulunamadı.", "Note not found.").to_string())?;
    if !m.is_file() {
        return Err(t!("Not bulunamadı.", "Note not found.").into());
    }
    if m.len() > NOT_SINIRI {
        return Err(t!("Not çok büyük.", "The note is too large.").into());
    }
    let metin = std::fs::read_to_string(&yol).map_err(|e| e.to_string())?;
    Ok(govde(&metin).to_string())
}

/// `[[Ad]]` bağlantısını kasada arar (Not penceresindeki bağlantılar için).
pub fn ada_gore_bul(kok: &Path, ad: &str) -> Option<String> {
    let hedef = baglanti_hedefi(&format!("[[{ad}]]"))?.to_lowercase();
    let mut bulunan: Option<String> = None;
    let mut sayac = 0usize;
    let mut yigin: Vec<(PathBuf, usize)> = vec![(kok.to_path_buf(), 0)];
    while let Some((klasor, derinlik)) = yigin.pop() {
        let Ok(okuyucu) = std::fs::read_dir(&klasor) else { continue };
        for g in okuyucu.flatten() {
            sayac += 1;
            if sayac > EN_COK_DOSYA {
                return bulunan;
            }
            let dad = g.file_name().to_string_lossy().to_string();
            if gizli(&dad) {
                continue;
            }
            let Ok(tur) = g.file_type() else { continue };
            if tur.is_symlink() {
                continue;
            }
            if tur.is_dir() {
                if derinlik + 1 < EN_DERIN {
                    yigin.push((g.path(), derinlik + 1));
                }
            } else if dad.strip_suffix(".md").map(|k| k.to_lowercase()) == Some(hedef.clone()) {
                let gor = goreli(kok, &g.path());
                if bulunan.as_ref().map(|b| gor.len() < b.len()).unwrap_or(true) {
                    bulunan = Some(gor);
                }
            }
        }
    }
    bulunan
}

#[cfg(test)]
mod testler {
    use super::*;

    fn gecici() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "projeler-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn on_bilgi_okunur() {
        let m = "---\ntur: proje-karti\nad: \"Lan \\\"Beam\\\"\"\nklasor: 'E:\\cloude\\x'\nsurum: v0.5.1 # yorum\netiketler: [a, b]\nliste:\n  - x\n---\n# Gövde\n";
        let h = on_bilgi(m).unwrap();
        assert_eq!(h["tur"], "proje-karti");
        assert_eq!(h["ad"], "Lan \"Beam\"");
        assert_eq!(h["klasor"], "E:\\cloude\\x");
        assert_eq!(h["surum"], "v0.5.1");
        assert_eq!(h["etiketler"], "[a, b]");
        assert_eq!(h["liste"], "");
        assert!(!h.contains_key("- x"));
    }

    #[test]
    fn on_bilgi_yoksa_none() {
        assert!(on_bilgi("# Başlık\ntur: proje-karti\n").is_none());
        assert!(on_bilgi("---\ntur: proje-karti\n").is_none(), "kapanmayan ön bilgi");
        assert!(on_bilgi("\u{feff}---\r\ntur: x\r\n---\r\n").is_some(), "BOM ve CRLF");
    }

    #[test]
    fn baglanti() {
        assert_eq!(baglanti_hedefi("[[LanBeam]]").as_deref(), Some("LanBeam"));
        assert_eq!(baglanti_hedefi("[[a/b/Not|Görünen]]").as_deref(), Some("Not"));
        assert_eq!(baglanti_hedefi("[[Not#Başlık]]").as_deref(), Some("Not"));
        assert_eq!(baglanti_hedefi("düz yazı"), None);
        assert_eq!(baglanti_hedefi("[[]]"), None);
    }

    #[test]
    fn govde_on_bilgisiz() {
        assert_eq!(govde("---\na: b\n---\n\n# Baş\nyazı"), "# Baş\nyazı");
        assert_eq!(govde("# Baş"), "# Baş");
        assert_eq!(govde("---\na: b\n"), "---\na: b\n");
    }

    #[test]
    fn kasa_taranir() {
        let k = gecici();
        std::fs::create_dir_all(k.join("P/Lan")).unwrap();
        std::fs::create_dir_all(k.join(".obsidian")).unwrap();
        std::fs::create_dir_all(k.join(".cop")).unwrap();
        std::fs::write(
            k.join("P/Lan/Lan-Kart.md"),
            "---\ntur: proje-karti\nad: \"LanBeam\"\nplatform: \"Android + Windows\"\ndurum: yayında\nindir: https://ornek/r\ngithub: javascript:alert(1)\nnot: \"[[LanBeam]]\"\n---\n# x\n",
        )
        .unwrap();
        std::fs::write(k.join("P/Lan/LanBeam.md"), "# Ayrıntı").unwrap();
        std::fs::write(k.join("P/Zebra-Kart.md"), "---\ntur: proje-karti\ndurum: beklemede\n---\n").unwrap();
        std::fs::write(k.join("P/ılık-Kart.md"), "---\ntur: proje-karti\nad: ılık\n---\n").unwrap();
        std::fs::write(k.join("P/Normal.md"), "---\ntur: not\n---\n").unwrap();
        std::fs::write(k.join(".cop/Eski-Kart.md"), "---\ntur: proje-karti\nad: Silinmiş\n---\n").unwrap();
        std::fs::write(k.join("P/Claudesuz-Rehber.md"), "# Rehber").unwrap();
        let l = tara(&k);
        assert!(l.kasa_var);
        let adlar: Vec<_> = l.projeler.iter().map(|p| p.ad.as_str()).collect();
        assert_eq!(adlar, ["ılık", "LanBeam", "Zebra"], "gizli klasör atlanır, ad yoksa dosya adı, Türkçe sıra");
        let lan = &l.projeler[1];
        assert_eq!(lan.yol, "P/Lan/Lan-Kart.md");
        assert_eq!(lan.indir, "https://ornek/r");
        assert_eq!(lan.github, "", "javascript: bağlantısı atılır");
        assert_eq!(lan.not_yol.as_deref(), Some("P/Lan/LanBeam.md"));
        assert_eq!(l.rehber_yol.as_deref(), Some("P/Claudesuz-Rehber.md"));
        assert_eq!(ada_gore_bul(&k, "lanbeam").as_deref(), Some("P/Lan/LanBeam.md"));
        assert_eq!(ada_gore_bul(&k, "Eski-Kart"), None, "çöp klasörü aranmaz");
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn kasa_yoksa() {
        let l = tara(Path::new("/yok/boyle/bir/klasor"));
        assert!(!l.kasa_var);
        assert!(l.projeler.is_empty());
    }

    #[test]
    fn not_okuma_guvenli() {
        let k = gecici();
        std::fs::create_dir_all(k.join("A")).unwrap();
        std::fs::create_dir_all(k.join(".obsidian")).unwrap();
        std::fs::write(k.join("A/n.md"), "---\na: b\n---\nmerhaba").unwrap();
        std::fs::write(k.join(".obsidian/x.md"), "gizli").unwrap();
        std::fs::write(k.join("A/x.txt"), "metin").unwrap();
        assert_eq!(not_oku(&k, "A/n.md").unwrap(), "merhaba");
        assert!(not_oku(&k, "../n.md").is_err());
        assert!(not_oku(&k, "/etc/passwd.md").is_err());
        assert!(not_oku(&k, ".obsidian/x.md").is_err());
        assert!(not_oku(&k, "A/x.txt").is_err());
        assert!(not_oku(&k, "A/yok.md").is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc", k.join("bag")).unwrap();
            assert!(not_oku(&k, "bag/hostname.md").is_err());
        }
        let _ = std::fs::remove_dir_all(&k);
    }
}
