//! Redmi Sunucu: ekransız Android telefonu ev sunucusuna çeviren yönetici program.

#[macro_use]
mod dil;
mod ayar;
mod baglanti;
mod denetci;
#[macro_use]
mod gunluk;
mod bekci;
mod bulut;
mod dns;
mod ekran;
mod onizleme;
mod paylas;
mod guncelleme;
mod indirme;
mod islem;
mod kopru;
mod mesaj;
mod beyin;
mod kasa;
mod projeler;
mod pil;
mod rss;
mod tailscale;
mod telegram;
mod video;
mod web;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const YARDIM: &str = "\
Redmi Sunucu

Kullanım:
  redmi-sunucu [calistir] [--ayar YOL]   Sunucuyu başlatır (varsayılan)
  redmi-sunucu pil-test [--dene] [--ayar YOL]
                                         Şarj kontrol dosyalarını gösterir; --dene ile 10 sn şarjı kesip açar
  redmi-sunucu sifre [--ayar YOL]        Panel kullanıcı adı ve şifresini yazar
  redmi-sunucu surum                     Sürümü yazar

Varsayılan ayar dosyası: /data/adb/redmi-sunucu/ayar.toml
";

fn main() {
    let argumanlar: Vec<String> = std::env::args().skip(1).collect();
    let mut komut = "calistir".to_string();
    let mut ayar_yolu = PathBuf::from(ayar::VARSAYILAN_AYAR_YOLU);
    let mut dene = false;
    let mut i = 0;
    while i < argumanlar.len() {
        match argumanlar[i].as_str() {
            "--ayar" => {
                i += 1;
                match argumanlar.get(i) {
                    Some(y) => ayar_yolu = PathBuf::from(y),
                    None => {
                        eprintln!("--ayar için yol verilmedi");
                        std::process::exit(1);
                    }
                }
            }
            "--dene" => dene = true,
            "-h" | "--help" | "yardim" => {
                print!("{YARDIM}");
                return;
            }
            k if !k.starts_with('-') => komut = k.to_string(),
            k => {
                eprintln!("Bilinmeyen seçenek: {k}\n\n{YARDIM}");
                std::process::exit(1);
            }
        }
        i += 1;
    }

    if komut == "surum" {
        println!("redmi-sunucu {}", web::SURUM);
        return;
    }

    let (ayar, uretildi) = match ayar::Ayar::yukle(&ayar_yolu) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("HATA: {e}");
            std::process::exit(1);
        }
    };

    dil::baslat(&ayar.dil, ayar_yolu.parent().map(|p| p.to_path_buf()));

    let kod = match komut.as_str() {
        "calistir" => calistir(ayar, uretildi, ayar_yolu),
        "pil-test" => pil::test_komutu(&ayar.pil, dene),
        "sifre" => {
            println!("Kullanıcı: {}\nŞifre: {}", ayar.kullanici, ayar.sifre);
            0
        }
        k => {
            eprintln!("Bilinmeyen komut: {k}\n\n{YARDIM}");
            1
        }
    };
    std::process::exit(kod);
}

fn calistir(ayar: ayar::Ayar, uretildi: bool, ayar_yolu: PathBuf) -> i32 {
    gunluk::dosya_ayarla(ayar.gunluk_dosyasi.clone());
    bilgi!("Redmi Sunucu {} başlıyor. Ayar: {}", web::SURUM, ayar_yolu.display());
    if uretildi {
        bilgi!("İlk çalıştırma: panel şifresi üretildi ve ayar dosyasına yazıldı ('redmi-sunucu sifre' ile görülebilir).");
    }
    if let Err(e) = std::fs::create_dir_all(&ayar.dosya_klasoru) {
        hata!("Dosya klasörü oluşturulamadı ({}): {e}", ayar.dosya_klasoru.display());
        return 1;
    }
    let calisma = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            hata!("Çalışma ortamı kurulamadı: {e}");
            return 1;
        }
    };
    calisma.block_on(async move { calistir_async(ayar, ayar_yolu).await })
}

async fn kapatma_sinyali() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = match signal(SignalKind::terminate()) {
            Ok(s) => s,
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
                return;
            }
        };
        tokio::select! {
            _ = term.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

async fn calistir_async(mut ayar: ayar::Ayar, ayar_yolu: PathBuf) -> i32 {
    // Ayar klasöründe "ayar-yok-tailscale" dosyası varsa uzaktan erişim kapalı.
    let veri_klasoru = ayar_yolu.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    if veri_klasoru.join("ayar-yok-tailscale").exists() {
        ayar.tailscale.aktif = false;
    }
    let ayar = Arc::new(ayar);
    let (kapat_tx, kapat_rx) = tokio::sync::watch::channel(false);

    let pil_durumu: pil::PaylasilanPil = Default::default();
    let akim_ayari = pil::AkimAyari::yukle(&veri_klasoru);
    let pil_is = tokio::spawn(pil::dongu(ayar.pil.clone(), akim_ayari.clone(), pil_durumu.clone(), kapat_rx.clone()));

    let mesajlar = mesaj::Mesajlar::default();
    tokio::spawn(mesajlar.clone().dongu(kapat_rx.clone()));

    let uzak: tailscale::PaylasilanUzak = Default::default();
    let uzak_is = tokio::spawn(tailscale::dongu(ayar.tailscale.clone(), uzak.clone(), kapat_rx.clone()));

    let guncelleme = guncelleme::yeni(web::SURUM);
    let guncelleme_is = tokio::spawn(guncelleme::dongu(ayar.guncelleme.clone(), guncelleme.clone(), kapat_rx.clone()));

    let indirici = indirme::Indirici::yeni(&ayar.indirme);
    let indirme_is = tokio::spawn(indirme::dongu(ayar.indirme.clone(), indirici.clone(), kapat_rx.clone()));

    let video = video::Video::yeni(&ayar.indirme, &ayar.dosya_klasoru);
    {
        let v = video.clone();
        tokio::spawn(async move { v.hazirla().await });
    }

    let islemler = {
        let ff = video.ffmpeg();
        let prog = ff.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
        let bulut = bulut::Bulut::yeni(&veri_klasoru, &prog, ayar.indirme.dns_sunuculari.clone(), ayar.kopru.dns_adresleri.clone());
        islem::Islemler::yeni(&ayar.dosya_klasoru, &prog, ff, bulut)
    };

    let telegram = telegram::Telegram::yeni(
        &veri_klasoru,
        ayar.indirme.program_klasoru.clone(),
        ayar.indirme.dns_sunuculari.clone(),
        &ayar.dosya_klasoru,
        video.clone(),
        indirici.clone(),
        pil_durumu.clone(),
        uzak.clone(),
    );
    let telegram_is = tokio::spawn(telegram.clone().dongu(kapat_rx.clone()));
    tokio::spawn(pil::uyari_dongusu(pil_durumu.clone(), telegram.clone(), kapat_rx.clone()));

    let kopru = kopru::Kopru::yeni(&veri_klasoru, ayar.kopru.clone(), ayar.indirme.dns_sunuculari.clone(), telegram.clone());
    let kopru_is = tokio::spawn(kopru.clone().dongu(kapat_rx.clone()));

    let beyin = beyin::Beyin::yeni(&veri_klasoru, kopru.clone(), ayar.tailscale.clone());
    tokio::spawn(beyin.clone().dongu(kapat_rx.clone()));
    {
        // MCP yalnız telefonun içinde dinler; dışarıya Tailscale Funnel açar.
        let yon = beyin.yonlendirici();
        let mut kapat = kapat_rx.clone();
        tokio::spawn(async move {
            match tokio::net::TcpListener::bind(("127.0.0.1", beyin::MCP_PORTU)).await {
                Ok(d) => {
                    let _ = axum::serve(d, yon).with_graceful_shutdown(async move { let _ = kapat.wait_for(|v| *v).await; }).await;
                }
                Err(e) => hata!("Beyin: MCP portu {} açılamadı: {e}", beyin::MCP_PORTU),
            }
        });
    }

    let rss = rss::Rss::yeni(&veri_klasoru, indirici.clone(), telegram.clone());
    tokio::spawn(rss.clone().dongu(kapat_rx.clone()));

    let servisler = denetci::baslangic_listesi(&ayar.servisler);
    let mut servis_isleri = Vec::new();
    for (i, s) in ayar.servisler.iter().enumerate() {
        servis_isleri.push(tokio::spawn(denetci::calistir(i, s.clone(), servisler.clone(), kapat_rx.clone())));
    }

    let (dinleyici, dinleme) = match baglanti::dinleyici(ayar.port) {
        Ok(d) => d,
        Err(e) => {
            hata!("Port {} dinlenemedi: {e}", ayar.port);
            let _ = kapat_tx.send(true);
            let _ = tokio::time::timeout(Duration::from_secs(5), pil_is).await;
            return 1;
        }
    };
    bilgi!("Panel hazır: port {} ({dinleme}). Klasör: {}", ayar.port, ayar.dosya_klasoru.display());
    let bekci = bekci::Bekci::yeni(&veri_klasoru);
    tokio::spawn(bekci.clone().dongu(
        ayar.clone(),
        pil_durumu.clone(),
        bekci::Isler { telegram: telegram.clone(), video: video.clone(), islemler: islemler.clone(), indirici: indirici.clone() },
        kapat_rx.clone(),
    ));
    for a in baglanti::adresler() {
        bilgi!("  {} {} ({})", a.arayuz, a.ip, a.tur);
    }

    let ekran = ekran::Ekran::yeni(
        &ayar
            .indirme
            .program_klasoru
            .clone()
            .or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())))
            .unwrap_or_else(|| PathBuf::from(".")),
    );
    let durum = web::Durum {
        ayar: ayar.clone(),
        pil: pil_durumu,
        akim_ayari,
        mesajlar,
        ekran: ekran.clone(),
        servisler,
        uzak,
        guncelleme,
        indirici,
        video,
        telegram,
        kopru,
        beyin,
        rss,
        islemler,
        bekci,
        onizleme: onizleme::Onizleme::yeni(&veri_klasoru),
        paylasimlar: paylas::Paylasimlar::yeni(&veri_klasoru),
        baslangic: Instant::now(),
        dinleme,
    };
    let uygulama = web::yonlendirici(durum);
    // Kapanışta açık uzun bağlantılar (ekran akışı, büyük indirme) beklenmez: ekran kapatılır, en çok 10 sn beklenir.
    let (sinyal_tx, mut sinyal_rx) = tokio::sync::watch::channel(false);
    let kapanis = {
        let ekran = ekran.clone();
        async move {
            kapatma_sinyali().await;
            ekran.kapat();
            let _ = sinyal_tx.send(true);
        }
    };
    let sunucu = async { axum::serve(dinleyici, uygulama).with_graceful_shutdown(kapanis).await };
    let sonuc = tokio::select! {
        s = sunucu => s,
        _ = async {
            let _ = sinyal_rx.wait_for(|v| *v).await;
            tokio::time::sleep(Duration::from_secs(10)).await;
        } => {
            uyari!("Açık bağlantılar 10 sn içinde kapanmadı; beklemeden kapanılıyor.");
            Ok(())
        }
    };
    if let Err(e) = &sonuc {
        hata!("Sunucu hatası: {e}");
    }
    bilgi!("Kapanıyor...");
    let _ = kapat_tx.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(5), pil_is).await;
    let _ = tokio::time::timeout(Duration::from_secs(5), uzak_is).await;
    guncelleme_is.abort();
    let _ = tokio::time::timeout(Duration::from_secs(5), telegram_is).await;
    let _ = tokio::time::timeout(Duration::from_secs(5), kopru_is).await;
    let _ = tokio::time::timeout(Duration::from_secs(8), indirme_is).await;
    for is in servis_isleri {
        let _ = tokio::time::timeout(Duration::from_secs(3), is).await;
    }
    bilgi!("Kapandı.");
    if sonuc.is_ok() { 0 } else { 1 }
}
