# Superb Warfare for Horizon

**Superb Warfare** Minecraft modunun (Mercurows, MC 1.21.1 NeoForge) **Horizon** (Minecraft Java'nın Rust tabanlı istemcisi) için sıfırdan Rust ile yeniden yazılmış, resmi olmayan ve ticari olmayan hayran portu.

Bu projede tüm oyun mekanikleri (balistik, araç fiziği, zırh delişi, güdümlü füzeler, radar/termal sensörler, dron sistemleri, makineler ve HUD) saf Rust ile yazılmıştır. 3B modeller, dokular ve sesler orijinal moddan dönüştürülmüştür.

> *English:* An unofficial, non-commercial fan port of the Superb Warfare Minecraft mod to Horizon (a Rust reimplementation of Minecraft Java). Gameplay code is rewritten in Rust; models, textures and sounds are converted from the original mod and remain the property of their authors.

---

## İçindekiler

1. [Neler Var? (Özellik Özeti)](#neler-var-özellik-özeti)
2. [Araç Zırh Seviyeleri ve Deliş Sistemi](#araç-zırh-seviyeleri-ve-deliş-sistemi)
3. [Kilitlenme Uyarı Sesi ve Flare Karşı Tedbir Sistemi](#kilitlenme-uyarı-sesi-ve-flare-karşı-tedbir-sistemi)
4. [Dron, Sensör ve Görüş Sistemleri](#dron-sensör-ve-görüş-sistemleri)
5. [Nasıl Oynanır? (Kontroller)](#nasıl-oynanır-kontroller)
6. [Detaylı Kurulum Rehberi](#detaylı-kurulum-rehberi)
7. [Klasör Yapısı ve Geliştirme](#klasör-yapısı-ve-geliştirme)
8. [Telif ve Kaynak](#telif-ve-kaynak)

---

## Neler Var? (Özellik Özeti)

### 1. Piyade Silahları ve Patlayıcılar (43+ Silah)
- **Gerçekçi Balistik:** Mermi hızı, yerçekimi, mesafe düşüşü, geri tepme, kalibre bazlı saçılma, nişan alma (ADS), kafa/gövde/bacak hasar çarpanları ve zırh delme oranları.
- **Silah Sınıfları:**
  - *Tabanca / SMG:* Glock 17, Glock 18, MP-443, M1911, MP5, Vector.
  - *Pompalı:* AA-12, M870, Ev Yapımı Pompalı, Trachelium, Secondary Cataclysm.
  - *Piyade Tüfeği / LMG:* AK-12, AK-47, HK416, M4, QBZ-95, QBZ-191, SKS, Marlin, MK-14, Insidious, Devotion, RPK, M60, Minigun.
  - *Keskin Nişancı & Anti-Materyel:* AWM, M98B, K98, Mosin-Nagant, SVD, Hunting Rifle, Sentinel, **NTW-20 (20 mm)**.
  - *Ağır & Özel:* M2HB (12.7 mm), M79 (40 mm bomba atar), **RPG-7**, **Javelin** (üstten vuruşlu anti-tank füzesi), **Igla 9K38** (omuzdan atılan hava savunma füzesi), Bocek (yay), Taser, QL-1031, Super Star Shooter, Tamir Aleti.
- **El Bombaları ve Yerleştirilebilirler:** Parça tesirli el bombası, RGO darbe bombası, M18 sis bombası (sağ tık basılı tutarak güç biriktirme), **C4 + Patlatıcı**, Claymore, BLU-43, TM-62 ve PTKM-1R anti-tank mayınları.
- **Silah İlerlemesi ve Takılar:** Kullanımla silah seviyesi/XP kazanma ve `B` menüsünden dürbün/namlu/dipçik/şarjör eklentileri takma.
- **Mermi Kutuları:** Normal Mermi Kutusu ve **Creative Mermi Kutusu** (`sbw:creative_ammo_box` — envanterdeyken tüm silahlar ve araçlar için mermi, yakıt ve enerji sınırsızdır).

### 2. Araçlar (40 Araç — Kara, Deniz, Hava ve Sabit Silahlar)
- **Tanklar:** T-90A, M1A2 Abrams, ZTZ-99A, YX-100, Prism Tank.
- **ZMA / ZPT:** BMP-2, M2 Bradley, LAV-25, LAV-150.
- **Hava Savunma:** LAV-AD (25 mm GAU-12 + Stinger), HPJ-11 CIWS.
- **Kundağı Motorlu Obüsler:** PLZ-05, FH-77BW (155 mm dolaylı atış + topçu işaretleyici).
- **Taşıyıcı & Hafif Kara:** Sodayo Pikap (silahsız / HMG / Roket / TOW), Askeri Kamyon, Tekerlekli Sandalye.
- **Helikopterler:** **AH-6 Little Bird** ve **Mi-28 Havoc** (askı kilidi `H`, roket, 30 mm / minigun, AGM-65 ve **2. koltukta tam 6 modlu dron sistemi**).
- **Uçaklar & Hava Gemileri:** A-10A Thunderbolt II (30 mm GAU-8 + MK-82 + AGM-65), J-16, AC-130H Gunship (40 mm Bofors + 105 mm M102), Ju-87 Stuka, KV-16, Tom-6, Kirov Zeplini, Happiest Ghast, Air Sheep, FPV Dron.
- **Deniz:** Speedboat, Tiny Speedboat.
- **Sabit Silahlar & Savunma:** TOW, Mortar (Havan), Type-63 MLRS, MK-42, MLE-1934, BL-132, Laser Tower, Waveforce Tower, Annihilator 420 mm.
- **Araç Mekanikleri:** Çoklu koltuk (`Alt+1..9`), bağımsız taretler, namlu ısınması & şarjör, yakıt tüketimi, araç içi envanter (`G`), enkaz/tamir sistemi ve yönlü zırh bölgeleri (ön zırh `0.65x`, yan `1.05x`, arka motor `1.55x`, üst `1.35x`).

### 3. Makineler, Malzemeler ve Üretim
- Araç Montaj Masası (`vehicle_assembling_table`), Şema Araştırma Masası (`blueprint_research_table`), Biyogaz Jeneratörü, Şarj İstasyonu, Süper Eşya Arayüzü, Uçak Katapultu, Araç Konuşlandırıcı, Cevherler (Kurşun, Gümüş, Tungsten) ve tam tarif seti.

---

## Araç Zırh Seviyeleri ve Deliş Sistemi

Tüm araçlar 3 zırh sınıfına ayrılır; mühimmatın gücü hedef aracın zırh sınıfından düşükse **hasar vermez (seker)**.

### Araç Zırh Sınıfları
| Zırh Seviyesi | Kapsam | Araçlar |
|---|---|---|
| **Düşük (`Low`)** | Taşıyıcılar, tekneler, dronlar, hafif sabitler | `sodayo_pick_up`, `truck`, `wheel_chair`, `speedboat`, `tiny_speedboat`, `drone`, `air_sheep`, `tom_6`, `mortar`, `tow`, `type_63` |
| **Orta (`Medium`)** | Hava savunmalar, ZMA/ZPT, helikopterler, uçaklar, zeplinler, obüsler, ağır sabitler | `lav_ad`, `hpj_11`, `bmp_2`, `bradley`, `lav_25`, `lav_150`, `ah_6`, `mi_28`, `a_10a`, `j_16`, `ac_130h`, `ju_87`, `kv_16`, `kirov`, `happiest_ghast`, `plz_05`, `fh_77bw`, `mk_42`, `mle_1934`, `bl_132`, `laser_tower`, `waveforce_tower`, `annihilator` |
| **Yüksek (`High`)** | Tanklar | `t_90a`, `m_1a_2`, `ztz_99a`, `yx_100`, `prism_tank` |

### Mühimmat Deliş ve Hasar Matrisi
| Mühimmat Sınıfı | Örnek Silah / Mermi | Düşük Zırh | Orta Zırh | Yüksek Zırh (Tank) |
|---|---|---|---|---|
| **Zayıf** | Tabanca, SMG, Pompalı, Piyade Tüfeği, 7.62 mm araç MG, Şarapnel, El bombası, anti-personel mayın | `1.0x` | ❌ Delmez | ❌ Delmez |
| **Orta** | Keskin nişancı (`AWM`, `M98B`, `SVD`...), `12.7 mm` M2HB/HMG, `20/25/30 mm` ZMA/AA topları, `40 mm` M79/HE, `105/120/125/155 mm` **HE**, Igla, Stinger/FIM-92, Havan HE, Sürü Dron | `1.0x` | `1.0x` | ❌ Delmez |
| **Güçlü — GAU-8** | A-10A / J-16 `30 mm GAU-8` | `1.0x` | `1.0x` | Az (`0.25x`) |
| **Güçlü — AP Füze / Roket** | Javelin, RPG-7, TOW, AGM-65 / KH-39, HE Roket, MLRS, TM-62 / PTKM-1R | `1.0x` | `1.0x` | Az (`0.30x`) |
| **Güçlü — AP Top / 20 mm AT** | NTW-20, 40 mm Bofors AP, 105/120/125/155 mm **AP** | `1.0x` | `1.0x` | Az-Orta (`0.35x`) |
| **Güçlü — Ağır Bomba / Süper** | MK-82 (500 lb), MK-84 (2000 lb), Annihilator 420 mm, Prism, Waveforce, C4 | `1.0x` | `1.0x` | Orta-Altı (`0.45x`) |
| **Güçlü — APFSDS** | 120 / 125 mm / YX-100 **APFSDS** | `1.0x` | `1.0x` | **Orta (`0.60x`)** |

*(Yönlü zırh çarpanı `ön 0.65x / yan 1.05x / arka 1.55x / üst 1.35x` deliş çarpanının üstüne uygulanır.)*

---

## Kilitlenme Uyarı Sesi ve Flare Karşı Tedbir Sistemi

- **Kilitlenme ve Füze Uyarı Sesleri:**
  - Bir araç (X) ya da piyade (Igla / Javelin) başka bir araca (Y) kilitlenirken Y aracında orijinal Superb Warfare uyarı sesleri çalar (`warning_locking` → kilitleniyor, `warning_locked` → kilitlendi).
  - Üzerine kilitli füze ateşlenip havadayken Y aracında sürekli `warning_missile` alarmı çalar.
- **Flare / Chaff Karşı Tedbiri (`V` tuşu — Hava Araçları):**
  - Her `[V]` basışında 8 adet parlayan ve yerçekimiyle düşen fiziksel flare fişeği bırakılır (bekleme 1 sn / 20 tick).
  - O basıştaki fişek salvosunun, araca kilitli her bir füze için **toplam %35 saptırma şansı** vardır.
  - Şans tutarsa füze hedef aracı bırakıp **doğrudan o flare fişeklerinden birine yönelir** ve havada imha olur; tutmazsa aracı kovalamaya devam eder (oyuncu tekrar `[V]` ile yeni salvo atabilir).

---

## Dron, Sensör ve Görüş Sistemleri

- **Sürü Dron Silahı** (`N` ile 6 mod; tank komutan koltukları, ZMA/obüs ve **Mi-28 + AH-6 helikopterlerinin 2. koltuklarında**):
  1. **Sürü Dron:** Hedefe toplu saldırı yapan kamikaze dron salvosu.
  2. **Kaşif Dron:** 1000 blok menzil, 300 blok genişlikte şerit taraması (keşif 15 sn).
  3. **360 Radar Dronu:** 8 yöne birden keşif taraması.
  4. **Jammer Dron:** Yolundaki düşman araçların kilit, termal, radar ve dron sistemlerini 1 dk bastırır.
  5. **Işık Dronları:** Hedef bölgeye **20 adet** ışık dronu gider (4x5 ızgara) ve her biri **4'lü ışık bloğu kümesi** (4x aydınlatma gücü) yakarak bölgeyi 2,5 dk boyunca gündüze çevirir.
  6. **Kamera Dronu:** `WASD` ile uçan silahsız keşif dronu (`Sağ tık` / `Shift` ile araca dönüş).
- **HUD ve Görüş:** 300 blokluk mini radar (sağ üst), gövde/taret yön göstergesi (sol alt), Termal (FLIR) ve Gece Görüşü (NVG) (`K` tuşu), manuel hedef kilidi (`X` basılı).

---

## Nasıl Oynanır? (Kontroller)

Tüm mod tuşları oyun içi **Ayarlar > Modlar > Superb Warfare** menüsünden değiştirilebilir.

### Piyade Kontrolleri
| Tuş | İşlev |
|---|---|
| `Sol tık` | Ateş et |
| `Sağ tık` | Nişan al (ADS / zoom) · El bombasında basılı tutunca güç biriktirir |
| `R` | Şarjör doldur |
| `V` | Atış modu değiştir (tekli / seri / otomatik) |
| `B` | Silah eklenti (takı) menüsü (`Z`/`X` yuva seç, `C` değiştir) |

### Araç Kontrolleri
| Tuş | İşlev |
|---|---|
| `Sağ tık` (araç eşyasıyla) | Aracı zemine yerleştir |
| `Sağ tık` (araca) | Araca bin |
| `W A S D` | Sürüş / uçuş kontrolü (1. koltuk — sürücü/pilot) |
| `Space` / `Ctrl` | Helikopter yükselme / alçalma · Uçak gaz |
| `Shift` | Araçtan in |
| `Alt + 1..9` | Koltuk değiştir (ör. helikopterde `Alt+2` ile dron/silahçı koltuğu) |
| `Sol tık` | Seçili araç silahıyla ateş et |
| `Sağ tık` | Nişangâh / zoom |
| `Fare tekerleği` | Koltuktaki silahlar arasında geçiş |
| `N` | Sonraki mermi türü (`AP`/`HE`/`APFSDS`/`Şarapnel`) veya dron modu |
| `V` | Kara araçlarında sis perdesi · Hava araçlarında **Flare/Chaff** |
| `K` | Termal (FLIR) / Gece Görüşü (NVG) geçişi |
| `X` (basılı) | Manuel hedef kilidi |
| `H` | Helikopter askı kilidi (hover lock) |
| `G` | Araç envanteri (yakıt ve mühimmat beslemesi) |

Ayrıntılı oynanış ipuçları ve radar/HUD renk kodları için [REHBER.md](REHBER.md) dosyasına bak.

---

## Detaylı Kurulum Rehberi

### Gereksinimler
- **Horizon Launcher `0.2.58` – `0.2.69`** gerekir.
  > **Önemli:** Launcher'ı `0.2.70` ve üstüne **güncelleme**; yeni sürümler `.hnmod` / `horizon-mixin.toml` native mod biçimini yüklemez.
- Mod, Horizon **`66f3981`** revizyonuna sabitlenmiştir (launcher bu sürümü ve kendi Rust araç zincirini otomatik indirir; sistemine ayrıca Rust kurman gerekmez).
- **Linux sistem paketleri (Ubuntu/Debian):**
  ```bash
  sudo apt install build-essential pkg-config libasound2-dev libudev-dev
  ```
- İlk derleme için internet bağlantısı ve birkaç GB boş disk alanı.
- **Güvenlik notu:** Bu bir *native* moddur; Rust kodu derlenip oyun istemcisine gömülür. `--trust-native-code` bayrağı bu izni onaylar. Tüm kaynak kodu bu depoda açıktır.

### Yöntem 1: Hazır Release Paketi ile Hızlı Kurulum (Önerilen)
1. [Releases](https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli/releases) sayfasından en son `sbw-horizon-<sürüm>.zip` dosyasını indir.
2. **Linux / macOS:**
   ```bash
   unzip sbw-horizon-*.zip
   cd sbw-horizon-*
   ./install.sh                  # "sbw" adlı profil oluşturur, derler ve içeriği kopyalar
   # Launcher PATH'te değilse:
   HORIZON_LAUNCHER=/yol/horizon-launcher ./install.sh
   ```
3. Oyunu başlat:
   ```bash
   horizon-launcher play --instance sbw
   ```

### Yöntem 2: Kaynaktan Kurulum (Linux / macOS / Windows)
1. Depoyu klonla:
   ```bash
   git clone https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli.git
   cd SuperbWarfare-for-Horizon-Cli
   ```
2. Horizon Launcher'da yeni bir profil (instance) oluştur (ör. `sbw-test`) veya komutla oluştur:
   ```bash
   horizon-launcher instance create sbw-test
   ```
3. Oyun kapalıyken native modu derle (ilk seferde birkaç dakika sürer, sonraki güncellemeler ~10–30 sn):
   ```bash
   horizon-launcher native-build sbw-horizon/mod --instance sbw-test --trust-native-code
   ```
4. İçerik paketini (modeller, dokular, sesler, tarifler, dil dosyaları) profil klasörüne kopyala:
   ```bash
   # Linux:
   mkdir -p ~/.local/share/horizon/instances/sbw-test/horizon-mods/sbw
   cp -r sbw-horizon/mod/content/. ~/.local/share/horizon/instances/sbw-test/horizon-mods/sbw/
   ```
   *(Windows / macOS'ta profil klasörünü `horizon-launcher instance list` ile bulup `sbw-horizon/mod/content/` içeriğini `<profil>/horizon-mods/sbw/` içine kopyala.)*
5. Profil klasöründeki `horizon-mods.txt` dosyasında `mod.sbw:true` satırının bulunduğundan emin ol (yoksa ekle).
6. Oyunu başlat:
   ```bash
   horizon-launcher play --instance sbw-test
   ```

### Sorun Giderme
- **Derleme hatası:** `~/.local/share/horizon-launcher/native/build.log` dosyasının son satırlarına bak.
- **Oyun logu:** `horizon-launcher logs` veya `<profil>/logs/latest.log`.
- **"made for another Horizon version":** Launcher `0.2.70+` kullanılıyor veya Horizon `66f3981` indirilemedi.
- **Derleme yarıda kesildiyse (`undefined hidden symbol`):** Launcher'ın `native/target/fast/` altındaki `.fingerprint/horizon-client-*` ve `incremental/horizon_client-*` klasörlerini silip yeniden derle.

---

## Klasör Yapısı ve Geliştirme

```text
sbw-horizon/
  engine/        Horizon'dan bağımsız saf Rust oyun motoru (balistik, silah, zırh delişi, sürüş, uçuş)
  mod/           Horizon native mod paketi
    api/         Mod API kodu (Hooks, HUD, sensörler, kilitlenme/flare, silah & araç ateşi)
    *.rs         Horizon mixin yardımcıları (araç tanımları, dünya köprüsü, sürüş, çizim, makineler)
    horizon-mixin.toml
    content/     İçerik paketi (eşyalar, 3B modeller, dokular, sesler, tarifler, TR/EN dil dosyaları)
  tools/         Varlık dönüştürücüler, `sync-engine.sh` ve paketleyici (`package.sh`)
```

```bash
# Engine testleri (100 birim testi)
cd sbw-horizon/engine && cargo test

# Engine değişikliklerini moda aktar ve kurulum zip'i üret (dist/)
bash sbw-horizon/tools/sync-engine.sh
bash sbw-horizon/tools/package.sh
```

---

## Telif ve Kaynak

- **Superb Warfare** © Mercurows ve katkıcıları. Orijinal mod: <https://github.com/Mercurows/SuperbWarfare>. `sbw-horizon/mod/content/` altındaki modeller, dokular ve sesler orijinal moddan dönüştürülmüştür ve sahiplerine aittir. Bu proje ticari değildir; hak sahipleri talep ederse ilgili varlıklar kaldırılır.
- **Horizon** © kendi geliştiricileri. Bu depo Horizon kaynak kodunu içermez ve ona yama yapmaz; tüm eklentiler modun kendi mixin dosyalarıyla çalışır.
- Orijinal `.jar` dosyası depoda yoktur.
