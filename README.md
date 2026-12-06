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
| Araçlar | Sodayo pikap ve silahlı türleri (ağır makineli, roketatar, TOW): sürüş, 1,5 blok tırmanma, koltuklar, taret, ateş, zoom, HUD |
| Yapım aşamasında | Tanklar ve diğer kara araçları, ardından su ve hava araçları |

Ayrıntılı kullanım için [REHBER.md](REHBER.md) dosyasına bak.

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

- Horizon launcher. Mod, Horizon `66f3981` sürümüne sabitlenmiştir.
- Linux: `build-essential pkg-config libasound2-dev libudev-dev`.
- Rust araç zincirini launcher kendisi indirir.

## Telif ve kaynak

- **Superb Warfare** © Mercurows ve katkıcıları. Orijinal mod: <https://github.com/Mercurows/SuperbWarfare>. Bu depodaki `sbw-horizon/mod/content/` altındaki modeller, dokular ve sesler orijinal moddan dönüştürülmüştür ve sahiplerine aittir. Bu proje ticari değildir, hiçbir gelir elde edilmez ve orijinal ekiple bağlantısı yoktur. Hak sahipleri isterse ilgili varlıklar kaldırılır; bunun için bir issue açılması yeterli.
- **Horizon** © kendi geliştiricileri. Bu depo Horizon kaynak kodunu içermez ve ona yama yapmaz; değişiklikler modun kendi mixin dosyalarıyla yapılır.
- Orijinal mod jar'ı depoda yoktur. Varlıkları yeniden üretmek için orijinal jar'ı resmi kaynağından indirmen gerekir (bkz. REHBER.md).
- Rust kodu ve araçlar topluluk kullanımına açıktır.
