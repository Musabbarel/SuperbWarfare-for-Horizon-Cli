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

| Fare tekerleği | Koltuktaki silahı değiştir |
| N | Sonraki mermi türü; sürü dronunda dron türü |
| V | Duman / flare |
| K | Termal / gece görüşü |
| X (basılı) | Manuel hedef kilidi |
| H | Helikopter askı kilidi |
| G | Araç envanteri (yakıt bidonu, mühimmat) |

Bütün mod tuşları **Ayarlar > Modlar > Superb Warfare** sayfasından değiştirilebilir.

- **Radar (sağ üst, 300 blok):** sarı = havada, kırmızı = keşfedilmiş, turuncu = araç, mavi = oyuncu, küçük yeşil = yerdeki canlı. Yer altındakiler görünmez.
- **Yön göstergesi (sol alt):** gövde yukarı sabit; sarı çizgi silah/taret, mavi çizgi bakış, K kuzey.
- **Termal / gece görüşü:** yalnız görüş çizgisindeki ya da keşfedilmiş canlılar çerçevelenir. X kilidi, kilitli füzeler ve sürü dron hedefi de aynı kurala uyar.
- **Araç Zırh Seviyeleri ve Deliş:** Taşıyıcı/hafif araçlar **Düşük**, hava savunma/ZMA/uçak/helikopter/obüsler **Orta**, tanklar **Yüksek** zırha sahiptir. Zayıf mühimmat yalnız Düşük, Orta mühimmat Orta ve altını, Güçlü mühimmat Yüksek zırhı deler (AP füzeler az, APFSDS orta hasar verir; delmeyen mermi 0 hasar verir).
- **Kilitlenme Uyarısı ve Flare (`V`):** Bir araç veya piyade senin aracına kilitlenirken/füze uçarken uyarı sesi çalar. Hava aracında `V` tuşu 8 fişekli flare salvosu bırakır (bekleme 1 sn); o basışta üzerine kilitli her füzenin sapıp flare'e gitmesi için toplam **%35 şans** vardır.
- **Sürü dron (N ile tür; tank komutanı, ZMA, obüs ve AH-6 / Mi-28 helikopterlerinin 2. koltuklarında):** Saldırı sürüsü; Kaşif (1000 blok, 300 blok genişlikte tarar, keşif 15 sn); 360 Radar (8 yön, dolum 8 kat); Jammer (yolundaki araçların kilit/termal/radarını 1 dk bastırır); **Işık (20 dron baktığın alana 4x5 ızgara halinde gidip her biri 4'lü ışık bloğu kümesiyle 4x aydınlatma sağlar, 2,5 dk sürer)**; Kamera (WASD ile uçan silahsız dron, sağ tık / Shift ile araca dön).
- **Yakıt ve mühimmat:** Araçlar yakıt harcar, araç silahları envanterdeki mermiyi kullanır. Creative modda ya da Creative mermi kutusu envanterdeyken sınırsız.

## 5. Bilinen sınırlar
- Çok oyunculu (LAN) araç desteği yazıldı ama henüz iki oyunculu test edilmedi. Araçta aynı anda tek oyuncu oturabilir.
- Termal görüş renk filtresi + çerçevelerdir (gerçek ısı shader'ı yok).
- Sunucu, ışık dronları yanıkken başka bir boyutta kapanırsa o boyutun görünmez ışık blokları kalabilir.
