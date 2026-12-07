# Superb Warfare for Horizon

**Superb Warfare** Minecraft modunun (Mercurows, MC 1.21.1 NeoForge) **Horizon** için Rust ile yeniden yazılmış, resmi olmayan ve ticari olmayan bir hayran portu. Horizon, Minecraft Java'nın Rust ile yeniden yazılmış istemcisidir.

Bu projede yalnızca oyun kodu yeniden yazılır. 3D modeller, dokular ve sesler orijinal moddan dönüştürülmüştür. Kaynaklar için aşağıdaki "Telif ve kaynak" bölümüne bak.

> *English:* An unofficial, non-commercial fan port of the Superb Warfare Minecraft mod to Horizon (a Rust reimplementation of Minecraft Java). Gameplay code is rewritten in Rust; models, textures and sounds are converted from the original mod and remain the property of their authors.

## Neler çalışıyor

| Bölüm | Durum |
|---|---|
| Silahlar | 40'tan fazla ateşli silah: balistik, geri tepme, saçılma, şarjör ve doldurma, atış modları, elde model ve nişan alma, silah seviyesi/XP ve eklentiler (takılar) |
| Patlayıcılar | RPG, M79, Javelin ve Igla (hedefe kilitlenen güdümlü füzeler), el bombaları (sağ tık basılı tutarak güç biriktirme), sis bombası |
| Mermiler | Mermi eşyaları, mermi kutusu, Creative mermi kutusu (her türlü mermi/yakıt/enerji ihtiyacını sınırsız karşılar) |
| Araçlar | Bütün orijinal araçlar: Sodayo pikaplar, tanklar (T-90A, M1A2, ZTZ-99A, YX-100), ZMA/ZPT (BMP-2, Bradley, LAV), obüsler, kamyon, tekneler, helikopterler, uçaklar, zeplinler, FPV dron ve sabit silahlar. Sürüş, koltuklar, taretler, yakıt, araç envanteri, enkaz durumu |
| HUD ve sensörler | Tank nişangâhı, mesafe ölçer, 300 blokluk radar, yön göstergesi, termal / gece görüşü, manuel kilit; sürü dron türleri (kaşif, 360 radar, jammer, ışık, kamera) |
| Çok oyunculu | Araç ağı yazıldı (girdi, koltuk, görsel senkron); LAN testi bekliyor |

Ayrıntılı kullanım için [REHBER.md](REHBER.md) dosyasına bak.

## Kurulum

[Releases](https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli/releases) sayfasından `sbw-horizon-<sürüm>.zip` dosyasını indir, aç ve `KURULUM.md` dosyasındaki adımları izle (Linux/macOS: `./install.sh`).

- **Horizon launcher 0.2.58 – 0.2.69 gerekir.** 0.2.70+ bu mod biçimini yüklemez.
- Native moddur: kod oyunla aynı yetkiyle, korumasız çalışır. Kaynak kodu bu depodadır.
- Paketi kaynaktan üretmek: `sbw-horizon/tools/sync-engine.sh && sbw-horizon/tools/package.sh` (çıktı `dist/`).

## Klasör yapısı

```
sbw-horizon/
  engine/        Horizon'dan bağımsız saf Rust oyun mantığı (balistik, silah, mühimmat, sürüş). `cargo test` ile test edilir
  mod/           Horizon native mod paketi
    api/         Mod API kodu (kancalar, HUD, ağ, silah ve araç ateşi)
    *.rs         Horizon içine mixin ile eklenen yardımcılar (araç varlığı, sürüş, çizim)
    horizon-mixin.toml
    content/     Oyuna kopyalanan içerik paketi (eşyalar, modeller, dokular, sesler, dil dosyaları)
  tools/         Orijinal jar'dan varlık çıkarma ve dönüştürme betikleri
```

## Gereksinimler

- Horizon launcher 0.2.58 – 0.2.69. Mod, Horizon `66f3981` sürümüne sabitlenmiştir.
- Linux: `build-essential pkg-config libasound2-dev libudev-dev`.
- Rust araç zincirini launcher kendisi indirir.

## Telif ve kaynak

- **Superb Warfare** © Mercurows ve katkıcıları. Orijinal mod: <https://github.com/Mercurows/SuperbWarfare>. Bu depodaki `sbw-horizon/mod/content/` altındaki modeller, dokular ve sesler orijinal moddan dönüştürülmüştür ve sahiplerine aittir. Bu proje ticari değildir, hiçbir gelir elde edilmez ve orijinal ekiple bağlantısı yoktur. Hak sahipleri isterse ilgili varlıklar kaldırılır; bunun için bir issue açılması yeterli.
- **Horizon** © kendi geliştiricileri. Bu depo Horizon kaynak kodunu içermez ve ona yama yapmaz; değişiklikler modun kendi mixin dosyalarıyla yapılır.
- Orijinal mod jar'ı depoda yoktur. Varlıkları yeniden üretmek için orijinal jar'ı resmi kaynağından indirmen gerekir (bkz. REHBER.md).
- Rust kodu ve araçlar topluluk kullanımına açıktır.
