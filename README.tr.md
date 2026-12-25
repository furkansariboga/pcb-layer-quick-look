<img src="docs/icon.png" width="128" alt="">

# PCB Layer Quick Look

Finder'da bir Gerber veya Excellon dosyası seçin, boşluk tuşuna basın ve devre kartının
katmanını görün. İstediğiniz kadar yakınlaştırın, çizim keskin kalır. Ücretsiz ve açık
kaynaktır.

![Yolları, pedleri ve alanlarıyla bir bakır katman, ve takım tablosuyla bir delik dosyası](docs/preview.png)

[English](README.md)

## Kurulum

Intel işlemcide macOS 10.15 veya sonrası, Apple silicon'da macOS 11 veya sonrası
gerekir. Tek uygulama ikisinde de çalışır.

### Homebrew ile

```bash
brew install --cask furkansariboga/tap/pcb-layer-quick-look
```

```bash
open "/Applications/PCB Layer Quick Look.app"
```

Uygulamayı kurduktan sonra yukarıdaki gibi bir kez açın. **Her `brew upgrade`
sonrasında da bir kez açın.** macOS, Quick Look eklentisini böyle bulur. Homebrew macOS
10.15'te çalışmaz, orada zip dosyasını kullanın.

Uygulama yalnızca yerel (ad hoc) imzalıdır, Apple tarafından onaylanmış (notarized)
değildir. [Cask](https://github.com/furkansariboga/homebrew-tap), indirme sırasında konan
karantina işaretini bu uygulamadan kaldırır, bu yüzden Gatekeeper onu denetlemez. Bunu
istemiyorsanız zip dosyasını kullanın.

- Güncelleme: `brew upgrade --cask pcb-layer-quick-look`, sonra uygulamayı bir kez açın.
- Kaldırma: `brew uninstall --cask pcb-layer-quick-look`

### Zip ile

1. [Sürümler](../../releases) sayfasından `PCBLayerQuickLook-….zip` dosyasını indirip açın.
2. **PCB Layer Quick Look** uygulamasını Uygulamalar klasörüne taşıyın.
3. Uygulamayı açın. Ücretli bir Apple hesabı gerektiği için uygulama onaylı (notarized)
   değildir. macOS açmayı reddederse Sistem Ayarları > Gizlilik ve Güvenlik bölümünde
   **Yine de Aç** seçeneğini kullanın ya da Terminal'de şunu çalıştırın:

   ```bash
   xattr -dr com.apple.quarantine "/Applications/PCB Layer Quick Look.app"
   ```

### Uygulamayı bir kez açın

macOS eklentiyi, uygulama ilk kez ve her güncellemeden sonra açıldığında bulur. Ardından
Finder'da bir dosya seçip boşluk tuşuna basın. Uygulama, eklentinin etkin olup olmadığını
da gösterir.

## Neleri gösterir

**Gerber** (RS-274X ve X2):

- Çizgiler, yaylar, pedler ve alanlar; koyu ve silen (clear) polarite
- Bütün standart açıklıklar (aperture) ve açıklık makroları; delikler, blok açıklıklar,
  tekrarlar, aynalama, döndürme ve ölçekleme
- Birçok dosyada hâlâ bulunan eski komutlar: `G54`, `G70`, `G90`, `IP`, `LN`, `MI`, `SF` gibi
- Dosyadaki bilgilerden veya dosya adından katmanın türü. Bakır, lehim maskesi, pasta,
  serigrafi ve kart sınırının kendi rengi vardır.
- İnce çizgiler ve alanlar; çizim küçükken de görünür kalır
- Çizimin boyutu; ped, çizgi ve alan sayısı

**Excellon** delik dosyaları:

- Delikler, yuvalar (`G85`), yaylı freze yolları ve tekrarlanan desenler
- Her takım için bir renk; çapını, delik ve yuva sayısını gösteren bir tablo
- Metrik ve inç dosyalar, ondalık noktalı veya noktasız. Birçok dosya sayı biçimini
  yazmaz. O zaman uygulama biçimi açıklama satırlarından ve sayıların uzunluğundan
  bulur. Sonuç kesin değilse turuncu bir yazı bunu söyler.

İmlecin konumu her zaman milimetre ve inç olarak görünür. Önizleme macOS'in açık veya koyu
görünümüne uyar, bir düğme bunu değiştirir. Finder küçük resimleri de gösterir. Uygulama
Türkçe ve İngilizcedir.

## Kullanım

| | Trackpad | Fare |
| --- | --- | --- |
| Taşıma | İki parmak, ya da tıklayıp sürükleme | Sürükleme |
| Yakınlaştırma | İki parmağı açıp kapatma, ya da Option + iki parmak | Tekerlek, ya da Option ile sürükleme |
| Tamamını gösterme | Çift tıklama, ya da iki parmakla çift dokunma | Çift tıklama |

Alttaki çubukta yakınlaştırma, katmanın tamamı ve açık veya koyu görünüm için düğmeler vardır.

## Dosya türleri

macOS bir dosyayı Quick Look'a uzantısına göre verir.

| | |
| --- | --- |
| Gerber | `.gbr` `.ger` `.gerber` `.art` `.pho` `.gtl` `.gbl` `.gts` `.gbs` `.gto` `.gbo` `.gtp` `.gbp` `.gko` `.gm1` `.gml` `.g1` `.g2` `.g3` `.g4` |
| Excellon | `.drl` `.xln` `.exc` `.ncd` |

Bu uzantıların bazıları başka dosyalarda da kullanılır: `.art` resim, `.gml` harita
olabilir. Uygulama içeriğe bakar. Dosya Gerber veya Excellon değilse önizleme bunu söyler,
küçük resim de düz simge olarak kalır. Aynı dosyalar için başka bir önizlemeniz varsa
hangisinin kullanılacağına macOS karar verir.

Bazı delik dosyalarının uzantısı `.txt`, `.nc`, `.tap` veya `.cnc` olur. Bunlar çoğunlukla
başka dosyalara ait olduğu için kullanılmaz. Görmek için bir kopyanın uzantısını `.drl` yapın.

## Neleri göstermez

Resimde bir şey eksikse üstteki turuncu yazı bunu söyler.

- Bir önizleme bir dosyayı gösterir. Kartın katmanları üst üste konmaz.
- Önizleme üretim verinizi denetlemez: tasarım kuralı hatası aramaz, katmanları veya
  bağlantıları karşılaştırmaz.
- Freze yolları takımın genişliğinde çizilir. Takım telafisi uygulanmaz.
- Açıklıkları ayrı bir dosyada tutan eski RS-274D biçimi desteklenmez.
- Çok ayrıntılı veya çok uzun süren dosyaların bir bölümü gösterilir. 300 MB'den büyük
  dosyalar açılmaz.

Kart sipariş etmeden önce tek denetim olarak bu önizlemeyi kullanmayın.

## Önizleme görünmüyorsa

- Uygulamayı açın. Eklentinin etkin olup olmadığını söyler.
- macOS'in dosya için hangi türü kullandığına bakın:

  ```bash
  mdls -name kMDItemContentType kart.gbr
  ```

  Yanıt `io.github.furkansariboga` ile başlamıyorsa dosyaya başka bir uygulama kendi türünü
  veriyordur. Lütfen o türü yazan bir issue açın.
- Quick Look'u yeniden başlatın:

  ```bash
  qlmanage -r
  ```

## Gizlilik ve güvenlik

Uygulama ağı kullanmaz ve hiçbir ayarı değiştirmez. Eklentiler macOS'in korumalı alanında
(sandbox) çalışır ve yalnızca gösterilen dosyayı okuyabilir. Okuyucu Rust ile yazılmıştır.
Süre ve şekil sayısı sınırlıdır; testler çok sayıda bozuk dosya okur.

## Derleme

Xcode, CMake, Python 3 ve Rust (`rustup` ile) gerekir.

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
```

```bash
scripts/build.sh
```

Bu komut derler, testleri çalıştırır, uygulamayı ve zip dosyasını `dist/` klasörüne yazar.
Ayrıntılar [İngilizce sayfada](README.md#build). Derleme hedefi macOS 10.15'tir, ama henüz
10.15 yüklü bir bilgisayarda deneme yapılmadı.

## İletişim

Sorunları [issues](../../issues) sayfasına yazın, ya da furkansaribogaci@gmail.com adresine.

## Lisans

[MIT](LICENSE). Uygulama bazı Rust kitaplıklarını içerir; metinleri
[third_party/NOTICES.md](third_party/NOTICES.md) dosyasında ve uygulamanın içinde,
`Contents/Resources/Licenses` klasöründedir.

Gerber Format, Ucamco'nun tescilli markasıdır. Diğer adlar sahiplerine aittir. Bu adlar
yalnızca uygulamanın hangi dosyaları okuduğunu söyler. Uygulama bağımsızdır; bu sahiplerle
bir bağlantısı yoktur ve onlar tarafından onaylanmamıştır.
