# Redmi Sunucu — turn an old rooted Android phone into a 24/7 home server

**English** · [Türkçe](README.tr.md)

**Got an old phone with a broken screen? Make it a home server:** web dashboard, file server, battery protection, downloads (links, torrents, YouTube), a Telegram download bot, Google Photos bridge and remote access — all in one Magisk module, written in Rust.

> ⬇️ **Download:** [latest release](../../releases/latest) (`redmi-sunucu-vX.Y.Z.zip`, flash in Magisk)
>
> 🌐 **Language:** the web panel, Telegram bot and installer speak **English and Turkish**. They follow the phone's language (Turkish phone → Turkish, anything else → English); you can change it in the panel (Status → Update card → Language).

Built and used daily on a Redmi Note 10 Pro (`sweet`) with a dead display. It should work on other rooted arm64 phones with Magisk (or KernelSU), but only this phone is tested.

## Features

- **Web dashboard:** battery %, temperature, charging state, free space, memory, network addresses
- **File server:** upload, download, browse, delete from the browser; play video and music with seeking; open images, PDFs and text
- **Battery protection (charge limit):** starts charging at 40 %, stops at 80 %, stops above 45 °C; charging is always restored if the program stops. Optional charge current limit (mA). Also scans [ACC](https://github.com/VR-25/acc)'s list of control files
- **Phone tab:** see and use the broken-screen phone from the browser (scrcpy-server: tap, swipe, Back/Home/Power, type text); read notifications and SMS
- **Service manager:** starts the programs you add and restarts them if they crash
- **Self-protection:** restarts within 5 s if it crashes; tuned against Android's low-memory killer, deep sleep and network throttling
- **Remote access (Tailscale):** reach the panel from outside over mobile data, encrypted, no port forwarding
- **File tools:** extract archives (zip, 7z, rar, tar.gz…), make zip/7z, convert video to MP4/720p/MP3 (7-Zip + ffmpeg on the phone)
- **Search, thumbnails, sharing:** filename search, photo/video thumbnails, password-less time-limited share links
- **Cloud:** upload or move files to Google Drive, OneDrive, Mega, WebDAV… (any rclone remote); Google sign-in works from the panel on a screenless phone
- **Download tab:** paste a link, magnet or .torrent; the phone downloads on your home connection (progress, speed, pause, cancel, pick files inside a torrent, auto-download new episodes from RSS)
- **Video sites:** paste a YouTube / ok.ru… link and choose quality (4K to 144p, audio-only M4A/MP3) with sizes; optional subtitles. yt-dlp + ffmpeg are bundled and updated from the panel
- **Telegram download bot:** add the bot to a group and post a link; the phone downloads it and the bot uploads the file to the group. Instagram, TikTok, X, Facebook and YouTube Shorts links download instantly (photos and albums via gallery-dl), IDM stream links work too; files over 2 GB are split. Send files from the PC or the phone to the group from the panel
- **Google Photos bridge:** photos/videos from your PC and other phones arrive via Syncthing, Google Photos backs them up from this phone, and uploaded files are removed after a delay. Per-file history in the panel, Telegram alerts, and a free-space guard so large archives never fill the phone
- **Notes vault (MCP):** an Obsidian vault synced with Syncthing, served by an MCP server over Tailscale Funnel so an AI assistant can search and edit notes even when the PC is off
- **Projects tab:** shows the project cards in the vault (notes with `tur: proje-karti` in their properties) as searchable, filterable cards: status, version, next step, Download button, the card and project note. Works in any browser on phone or PC; open it directly at `…/#projeler`.
- **Update from the panel:** new versions are announced in the panel; **Update** downloads, verifies and installs them via Magisk — no PC needed
- **Wireless ADB:** port 5555 opens on every boot (`adb connect PHONE_IP:5555`)

## Install

1. Download `redmi-sunucu-vX.Y.Z.zip` from [Releases](../../releases).
2. Install it as a module in Magisk (or from a PC: `adb push` then `su -c magisk --install-module file.zip`).
3. Reboot the phone.
4. On a device in the same Wi-Fi, open `http://PHONE_IP:8080`.
5. User name `admin`. To see the password: `adb shell su -c /data/adb/modules/redmi-sunucu/redmi-sunucu sifre`

Phone screen completely dead and USB debugging off? See [ekransiz-android-scrcpy](https://github.com/bengutamga/ekransiz-android-scrcpy) and [telefon-ekrani](https://github.com/bengutamga/telefon-ekrani).

## Remote access (Tailscale)

1. Create a free Tailscale account: https://tailscale.com
2. Open the panel on your home network, press **Tailscale'e giriş yap** (sign in to Tailscale) in the *Uzaktan erişim* (remote access) card and approve with your account.
3. Install Tailscale on the phone you carry and sign in with the same account.
4. Open the `http://100.x.x.x:8080` address shown on the card (works on mobile data).

Tailscale runs in userspace mode: it doesn't touch the phone's own network routing, it only forwards incoming connections to the panel (and wireless ADB). Only devices in your Tailscale account can connect.

## Settings

File: `/data/adb/redmi-sunucu/ayar.toml` (created on first start). Reboot after editing.

```toml
port = 8080
kullanici = "admin"                 # user name
sifre = "..."                       # password; empty = generate a new one
dosya_klasoru = "/sdcard/Sunucu"    # shared folder
gunluk_dosyasi = "/data/adb/redmi-sunucu/gunluk.txt"   # log file

[pil]                   # battery
aktif = true
alt_sinir = 40          # start charging below this %
ust_sinir = 80          # stop charging at this %
max_sicaklik = 45.0     # °C, stop charging above
aralik_sn = 30          # check interval, seconds

[tailscale]
aktif = true            # remote access
tun = false             # true: try a TUN interface (touches the phone's routing)
makine_adi = "redmi-sunucu"

[indirme]               # downloads
aktif = true
ayni_anda = 2           # parallel downloads
min_bos_yuzde = 5       # pause downloads below this free-space %
paylasim_dakika = 0     # minutes to seed after a torrent finishes
hiz_siniri_kb = 0       # total speed limit KB/s; 0 = unlimited

[guncelleme]            # updates
otomatik_kontrol = true # check on start and every 12 h (never installs by itself)
```

To skip a system tweak, create an empty file in `/data/adb/redmi-sunucu/`:
`ayar-yok-uyku-kilidi` (no wake lock), `ayar-yok-doze` (keep Doze), `ayar-yok-kablosuz-adb` (no wireless ADB), `ayar-yok-tailscale` (no remote access).

## Test battery protection

```
adb shell su -c /data/adb/modules/redmi-sunucu/redmi-sunucu pil-test          # list control files
adb shell su -c /data/adb/modules/redmi-sunucu/redmi-sunucu pil-test --dene   # cut charging for 10 s, then restore
```

## Uninstall

Remove the module in Magisk and reboot. Charging, sleep and Doze settings return to normal. Settings and logs stay in `/data/adb/redmi-sunucu`.

## Security

The panel is password-protected. On the home network the connection is plain HTTP. Use Tailscale (end-to-end encrypted) for outside access — do not expose the port to the internet through your router.

## License

[MIT](LICENSE)
