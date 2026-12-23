<p align="center"><img src="assets/logo.svg" width="88" alt=""></p>
<h1 align="center">StoryForge</h1>
<p align="center">Roman ve öykü için çevrimdışı yazı atölyesi. Her kitap, size ait tek bir dosya.</p>
<p align="center"><a href="README.md">English</a> · <a href="docs/USER_GUIDE.md">Kullanım kılavuzu (İngilizce)</a></p>

![Bölüm yazma ekranı](docs/screenshots/write-dark-tr.png)

## Neden

Uzun bir hikâye yalnızca metinden oluşmaz: kim neyi biliyor, olaylar hangi sırayla yaşandı, hangi bölüm hâlâ taslak? StoryForge metni ve bu bilgiyi bir arada tutar; hesap ve sunucu gerektirmez. Türkçe kurallarını bilir: `IŞIK` araması `ışık` sözcüğünü bulur, `Elif’in` Elif'in geçtiği bir yer sayılır.

## Özellikler

- Biçimlendirme, otomatik kayıt, odak modu ve dört aşama (fikir, taslak, düzeltme, son) sunan **bölüm editörü**
- Her bölümün **önceki sürümleri**: paragraf paragraf karşılaştırma ve tek tıkla geri alma; silinen bölümler için çöp kutusu
- **Karakterler, yerler, nesneler ve notlar**; her adın geçtiği bölümlerle birlikte
- Olayları hikâye sırasıyla gösteren, sırası dışında anlatılanları işaretleyen **zaman çizelgesi**
- Kitabın dilinin kurallarıyla **arama**
- **Hedefler**: günlük ve kitap boyu kelime hedefi, üst üste günler, on iki haftalık takvim
- EPUB 3, Markdown ve TXT **dışa aktarma**; Markdown ve TXT **içe aktarma**
- **Yedekler**: kitap her açıldığında bir kopya alınır, en yeni on tanesi saklanır
- Türkçe ve İngilizce, açık ve koyu tema, yalnızca klavyeyle kullanım

## Kurulum

Windows 10 veya 11 (x64) ve güncel Windows'ta hazır gelen WebView2 gerekir. ZIP dosyasını [sürümler sayfasından](https://github.com/zaferaltun05/story-forge/releases) indirin, `SHA256SUMS.txt` ile karşılaştırın, açın ve `StoryForge.exe` dosyasını başlatın. Paketi kendiniz de derleyebilirsiniz:

```powershell
git clone https://github.com/zaferaltun05/story-forge.git
cd story-forge
./build.ps1          # testler, ardından releases/<sürüm> içinde taşınabilir zip
./build.ps1 -Installer   # ayrıca kurulum dosyası (Tauri bir kez NSIS indirir)
```

Program kod imzalı değildir, bu yüzden SmartScreen uyarı gösterebilir.

**Denemek için** kitaplıkta *Örnek kitabı aç* düğmesine basın.

## Güvenlik ve gizlilik

Program ağ isteği yapmaz. Kitaplar, ayarlar ve yedekler bilgisayarınızda kalır ve **şifrelenmez**. Ayrıntılar: [SECURITY](SECURITY.md), [PRIVACY](docs/PRIVACY.md), [bilinen sınırlar](docs/KNOWN_LIMITATIONS.md).

## Nasıl geliştirildi?

StoryForge, insan yönlendirmesiyle yapay zekâ kodlama ajanları (Claude Code ve Antigravity) kullanılarak geliştirildi. Kodu, yazmayan bir ajan ayrıca denetledi; bkz. [docs/REVIEW.md](docs/REVIEW.md).

## Lisans

[MIT](LICENSE)
