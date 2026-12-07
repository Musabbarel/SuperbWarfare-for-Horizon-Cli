# Superb Warfare for Horizon — Kurulum

Resmi olmayan, ticari olmayan hayran portu. Modeller, dokular ve sesler orijinal Superb Warfare modundan
(Mercurows) dönüştürülmüştür ve sahiplerine aittir.

## Gereksinimler
- **Horizon launcher 0.2.58 – 0.2.69.** 0.2.70 ve sonrası bu mod biçimini (`horizon-mixin.toml`) yüklemez.
  Launcher'ı güncelleme.
- Mod Horizon `66f3981` sürümüne sabitlenmiştir; launcher bu sürümü derleme sırasında kendisi indirir.
- Rust kurmana gerek yok: launcher kendi Rust araç zincirini indirir.
- İnternet (ilk derleme) ve birkaç GB boş disk.

> **Uyarı:** Bu bir *native* moddur. Kodu derlenip oyunun içine gömülür ve korumasız çalışır.
> Yalnız güvendiğin kaynaktan kur. Kaynak kodu bu depodadır.

## Linux / macOS (otomatik)
```bash
unzip sbw-horizon-0.1.0.zip
cd sbw-horizon-0.1.0
./install.sh            # ya da: bash install.sh — "sbw" adlı instance oluşturur ve kurar
# ya da: ./install.sh "Benim Instance" -y
horizon-launcher play --instance sbw
```
Launcher PATH'te değilse: `HORIZON_LAUNCHER=/yol/horizon-launcher ./install.sh`

## Elle kurulum (Windows dahil)
1. Arşivi aç. İçinde `sbw/` klasörü (mod) var.
2. Bir Horizon instance'ı oluştur (launcher penceresinde ya da `horizon-launcher instance create sbw`).
3. Modu derle:
   ```
   horizon-launcher native-build "<arşiv>/sbw" --instance sbw --trust-native-code
   ```
4. Instance klasörünü bul: `horizon-launcher instance list` (her instance'ın oyun klasörünü yazar).
5. `sbw/content/` içindekileri `<instance klasörü>/horizon-mods/sbw/` içine kopyala.
6. `<instance klasörü>/horizon-mods.txt` dosyasında `mod.sbw:true` satırı olsun (yoksa ekle).
7. Oyunu başlat: `horizon-launcher play --instance sbw`.

## Kontroller (Ayarlar > Modlar > Superb Warfare'den değiştirilebilir)
| Tuş | İş |
|---|---|
| Sol tık / Sağ tık | Ateş / nişan (araçta zoom) |
| R / V / B | Silah: şarjör, atış modu, takı menüsü (Z/X/C menüde gezinme) |
| Sağ tık (araca) | Bin; Shift: in |
| Alt + 1..9 | Araç koltuğu değiştir |
| Fare tekerleği | Koltuktaki silahı değiştir |
| N | Sonraki mermi türü / sürü dronunda dron türü |
| V | Araç dumanı / flare |
| K | Termal / gece görüşü |
| X (basılı) | Manuel hedef kilidi |
| H | Helikopter askı kilidi |
| G | Araç envanteri |

Ayrıntılar: depodaki `REHBER.md`.

## Sorun giderme
- Derleme hatası: `~/.local/share/horizon-launcher/native/build.log` dosyasının sonuna bak.
- Oyun logu: `horizon-launcher logs`.
- "made for another Horizon version": launcher 0.2.70+ kullanıyorsun ya da Horizon `66f3981` indirilemedi.
