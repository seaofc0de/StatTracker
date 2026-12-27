# Nabız

Windows için minimal, %100 yerel bilgisayar kullanım istatistikleri uygulaması.  
**Tauri v2 + React + TypeScript + Rust + SQLite** ile geliştirilmiştir.

## Özellikler

- **Uygulama Süre Takibi:** Ön planda aktif kullanılan uygulamaların süresini ve son pencere başlığını kaydeder.
- **Arka Plan İzin Listesi:** Sadece seçtiğin uygulamalar (varsayılan: `Spotify`, `Discord`, `Slack`, `Microsoft Teams`, `Telegram`, `WhatsApp`) arka planda süre biriktirir; açık unutulan diğer uygulamalar listeyi kirletmez.
- **Klavye İstatistikleri:** Hangi tuşa kaç kez basıldığını sayar ve Türkçe Q ısı haritasında gösterir.
- **Fare İstatistikleri:** Sol, sağ, orta ve yan tuş (`XButton1/2`) tıklamaları ile kaydırma sayılarını ayrı ayrı takip eder.
- **İnternet Kullanımı:** Loopback dışı ağ arayüzlerinden indirilen / yüklenen toplam veriyi (MB/GB) ve anlık hızı ölçer.
- **Boşta Kalma (Idle) Algılama:** 3 dakika hareketsizlikte aktif süre yerine boşta süresine yazar.
- **Zaman Aralıkları:** Bugün, 7 Gün, 30 Gün ve **Tümü** (tüm zamanlar).
- **Sistem Tepsisi & Otomatik Başlatma:** Pencere kapatıldığında tepside çalışmaya devam eder; ayarlardan Windows açılışında sessizce başlama açılabilir.
- **Tema & Dışa Aktarma:** Açık/koyu tema desteği, JSON dışa aktarma ve tek tıkla veri sıfırlama.

## Gizlilik

Yazdığınız metinler veya şifreler **asla** kaydedilmez. Yalnızca tuş başına toplam sayaçlar ve istatistikler `%LOCALAPPDATA%\Nabiz\nabiz.db` dosyasında yerel olarak tutulur.

## Geliştirme ve Derleme

```powershell
npm install
npm run tauri dev     # Geliştirme modunda başlat
npm run tauri build   # Windows exe / kurulum paketi üret
```
