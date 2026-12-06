# Rehber: kurulum, derleme ve oynanış

## 1. Kurulum

1. Horizon launcher'ı kur, hesabınla giriş yap ve oyunu bir kez aç.
2. Bir oyun profili (instance) oluştur ve `66f3981` ile başlayan native sürümü seç. `nightly-*` sürümlerini seçme.
3. Depoyu klonla:
   ```bash
   git clone https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli.git
   cd SuperbWarfare-for-Horizon-Cli
   ```

## 2. Derleme ve yükleme

Oyun kapalıyken çalıştır. `PROFIL` yerine kendi profilinin adını yaz.

```bash
# Native mod derlemesi (ilk seferde uzun sürer; sonraki derlemeler birkaç dakika)
horizon-launcher native-build sbw-horizon/mod --instance PROFIL --trust-native-code

# İçerik paketini (eşyalar, modeller, sesler) profile kopyala
cp -r sbw-horizon/mod/content/. ~/.local/share/horizon/instances/PROFIL/horizon-mods/sbw/

# Oyunu aç
horizon-launcher play --instance PROFIL --creative
```

`--trust-native-code` seçeneği, modun kaynak kodunu okuduğunu ve bilgisayarında tam yetkiyle çalışmasına izin verdiğini onaylar. Kodu inceleyip öyle kullan.

- **Derleme kesilirse:** Yarıda kalan derleme bağlayıcı (linker) önbelleğini bozabilir ve "undefined hidden symbol" hatası verebilir. Bu durumda launcher'ın `native/target/fast/` klasöründeki `.fingerprint/horizon-client-*` ve `incremental/horizon_client-*` klasörlerini silip yeniden derle.
- **Log dosyaları:** Oyun logu profildeki `logs/latest.log`, derleme logu launcher'ın `native/build.log` dosyasıdır.

### Engine testleri

Saf Rust oyun mantığının testleri:

```bash
cd sbw-horizon/engine && cargo test
```

`engine/` altında değişiklik yaptıysan, derlemeden önce kopyayı moda aktar:

```bash
bash sbw-horizon/tools/sync-engine.sh
```

## 3. Varlıkları yeniden üretmek (isteğe bağlı)

`content/` hazır gelir. Varlıkları orijinal moddan baştan üretmek istersen:

1. Orijinal `superbwarfare-0.8.9.2-hotfix-mc1.21.1-*.jar` dosyasını resmi kaynağından indir ve depo kök klasörüne koy (`.gitignore` sayesinde depoya eklenmez). Ya da yolunu betiğe argüman olarak ver.
2. Betikleri çalıştır:
   ```bash
   python3 sbw-horizon/tools/extract_sbw.py [jar-yolu]   # -> sbw-horizon/extracted/
   python3 sbw-horizon/tools/build_gun_content.py
   python3 sbw-horizon/tools/build_vehicle_content.py
   ```

## 4. Oynanış

Bütün eşyalar Creative envanterinde **Superb Warfare** sekmelerinde: silahlar, mermiler ve araçlar.

### Silahlar
| Tuş | İşlev |
|---|---|
| Sol tık | Ateş |
| Sağ tık | Nişan al (zoom). El bombalarında basılı tutunca güç toplar, bırakınca atar |
| R | Doldur |
| V | Atış modunu değiştir |
| B | Eklenti (takı) menüsü; Z/X ile yuva seç, C ile değiştir |

- **Güdümlü füzeler (Javelin, Igla):** Nişan alıp hedefte tut. Kilit tamamlanınca ateşle; füze hedefi izler.
- **Creative mermi kutusu:** Envanterinde olduğu sürece bütün silahlar ve sistemler için mermi, yakıt ve enerji sınırsız olur.

### Araçlar
| Tuş | İşlev |
|---|---|
| Sağ tık (araç eşyasıyla) | Aracı zemine yerleştir |
| Sağ tık (araca) | Bin |
| W A S D | Sür (yalnız 1 numaralı koltuk, sürücü) |
| Shift | İn |
| Alt + 1…9 | O numaralı koltuğa geç |
| Sol tık | Araç silahıyla ateş et (nişancı koltuğunda; roketatarda sürücü) |
| Sağ tık | Araç silahıyla zoom ve nişangâh |

- **Koltuk paneli:** Ekranın sağında görünür. Direksiyon simgesi sürücü koltuğunu, mermi simgesi silahlı koltukları gösterir.
- **Mermi göstergesi:** Silahlı koltuktayken sağ altta silah adını, mermi durumunu ve doldurma süresini gösterir.

**Şu an askıda:** Araç yakıtı (benzin bidonu), araç envanteri ve araç silahlarındaki mermi şartı. Araçlar yakıtsız çalışır, araç silahları sınırsız ateş eder.

## 5. Bilinen sınırlar
- Araç taretinin ve tekerleklerinin hareketi yalnızca senin bindiğin araçta görünür. Çok oyunculu araç desteği henüz yok.
- Alt+sayı ile koltuk değiştirirken alttaki eşya çubuğu bir an kayabilir.
