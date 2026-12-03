Berikut memonya, ditulis untuk diputuskan oleh seorang matematikawan, bukan untuk diimplementasikan oleh seorang programmer.

---

# Konvensi matematis yang masih terbuka — lima keputusan

**Konteks.** Ini adalah mesin kalkulator yang mereproduksi perilaku TI-Nspire CX II CAS. Jawaban dari implementasi referensi adalah spesifikasinya: di tempat perangkat sudah diukur, keluarannya menang atas kerapian matematis. Masih ada lima pertanyaan yang benar-benar bersifat matematis, bukan mekanis. Masing-masing perlu diputuskan; sisa pekerjaannya sudah terjadwal.

---

## Q1. Data eigen — **DIPUTUSKAN: B (radikal eksak)**

**Terukur (perangkat, `[1 2; 3 4]`):**

```
eigVl → {-0.372281, 5.37228}
eigVc → [ -0.824565  -0.415974 ]
        [  0.565767  -0.909377 ]
```

**Juga terukur (perangkat sama, mode real, sesi lanjutan):**

```
eigVl([1,1;0,2]) → {1., 2.}                     menaik; nilai eigen bulat pun tetap bertanda titik
eigVc([1,1;0,2]) → [1. 0.707107; 0. 0.707107]   vektor eigen bulat (1,0),(1,1), dinormalisasi satuan
eigVl([1,1;0,1]) → {1., 1.}                     defektif: akar berulang, tanpa galat
eigVc([1,1;0,1]) → [1. -1.; 0. 1.E-15]          kolom kedua = arah yang sama + derau 10⁻¹⁵
eigVl([0,-1;1,0]) → "Error: Non-real result"     spektrum kompleks ditolak di mode real
approx((5+√33)/2) → 5.37228   approx((5−√33)/2) → −0.372281   digit eigVl adalah bilangan-bilangan ini
```

**Keputusan yang diambil: B — nilai eigen eksak, vektor eigen tanpa normalisasi.**

Nilai eigen dicetak sebagai bilangan aljabar eksak; vektor eigen tidak dinormalisasi.

**Keluaran untuk matriks acuan**, dengan polinomial karakteristik λ² − 5λ − 2 sehingga spektrumnya
{(5 − √33)/2, (5 + √33)/2}:

```
eigVl → {(5 − √33)/2, (5 + √33)/2}
eigVc → ( 4        4      )
        ( 3−√33    3+√33  )
```

Penurunannya: vektor eigen memenuhi y = ((λ−1)/2)·x. Untuk λ₊ = (5+√33)/2, (λ₊−1)/2 = (3+√33)/4,
sehingga dengan x = 4 diperoleh y = 3+√33; untuk λ₋ = (5−√33)/2 diperoleh y = 3−√33.

**Koreksi atas memo sebelumnya.** Di bawah B vektor eigennya **bukan bilangan bulat**, melainkan
elemen ℚ(√33) — untuk matriks ini (4, 3±√33). Jadi B bukan "vektor bulat yang rapi", melainkan
menuntut aritmetika surd (aritmetika atas perluasan kuadratik ℚ(√m)).

**Mengapa B sekaligus menyelesaikan pertanyaan normalisasi.** Norma-2 satuan tidak cocok dengan
eksakness di sini: untuk (4, 3+√33) kuadrat normanya 16 + (3+√33)² = 58 + 6√33, irasional, sehingga
vektor satuan menuntut radikal bersarang √(58+6√33). Tanpa normalisasi adalah satu-satunya bentuk di
mana B tetap bersih — kedua keputusan itu saling mendukung, bukan bertentangan.

**Dua sub-keputusan yang masih terbuka.**

1. **Tanda.** (4, 3+√33) dan (−4, −(3+√33)) adalah vektor eigen yang sama. Di bawah A pilihan
   perangkat arbitrer; di bawah B sebuah aturan harus dituliskan. Usulan: komponen non-nol pertama
   positif, setelah penskalaan rasional positif terkecil yang menghapus penyebut.
2. **Spektrum defektif dan kompleks.** Keduanya kini terukur, dan pengukurannya menentang kesetiaan:
   spektrum kompleks sudah menjadi galat (`"Error: Non-real result"`), tetapi matriks defektif
   diam-diam mengembalikan kolom kembar plus derau `1.E-15`. **Usulan: jadikan galat**, karena
   `1.E-15` adalah artefak floating-point, bukan jawaban. Perlu dipilih galat yang mana, dan apakah
   vektor eigen tergeneralisasi (rantai Jordan) di luar cakupan.

**Urutan** mengikuti perangkat: menaik secara numerik. Dengan nilai eksak urutannya sama,
(5−√33)/2 < (5+√33)/2.

---

## Q2. Bentuk normal radikal — aturan yang dipakai (**DISETUJUI**)

**Status: disetujui seluruhnya, dengan kondisi yang tertulis di bagian ini** — termasuk tidak
menggabungkan surd sejenis (itu tugas `simplify`, bukan tampilan) dan tanda tidak pernah masuk ke
dalam radikal.

**Terukur.** Varians sampel dari {1,2,3,4} adalah 5/3 dan perangkat mencetak simpangan baku sampel
sebagai **√15/3**. Populasi: 5/4 dan **√5/2**. Jadi perangkat merasionalkan penyebut.

**Rumusan sebelumnya ambigu** karena mencampur dua radikan berbeda (`n` dan `a/b`). Berikut rumusan
yang setiap simbolnya didefinisikan.

**Simbol.**

| Simbol | Arti | Kendala |
|---|---|---|
| `a` | pembilang radikan, sebelum dirasionalkan | bilangan bulat, `a > 0` (tanda ditangani di luar radikal) |
| `b` | penyebut radikan | bilangan bulat, `b > 0` |
| `a/b` | radikannya | sudah **paling sederhana**: gcd(a, b) = 1 |
| `m` | **bagian bebas kuadrat** dari hasil kali `a·b` | bilangan bulat, `m ≥ 1`, tidak ada prima yang membaginya dua kali |
| `s` | **bagian kuadrat** dari hasil kali yang sama | bilangan bulat, `s ≥ 1` |
| `ab = s²·m` | faktorisasi yang mendefinisikan `s` dan `m` | tunggal untuk setiap `ab > 0` |

**Aturannya, dalam tiga langkah.**

1. **Rasionalkan** — keluarkan penyebut dari bawah akar: √(a/b) = √(ab)/b. Langkah ini hanya
   membutuhkan `b > 0`, dan itulah sebabnya penyebut muncul kembali di luar akar.
2. **Pecah** hasil kali `ab` menjadi bagian kuadrat dan bagian bebas kuadrat: `ab = s²·m`, sehingga
   √(ab) = s·√m.
3. **Satukan** — hasilnya **√(a/b) = (s/b)·√m**.

**Contoh kerja.**

| Radikan `a/b` | `a` | `b` | `ab = s²m` | `s` | `m` | Keluaran `(s/b)·√m` |
|---|---|---|---|---|---|---|
| 5/3 | 5 | 3 | 15 = 1²·15 | 1 | 15 | √15/3 |
| 1/2 | 1 | 2 | 2 = 1²·2 | 1 | 2 | √2/2 |
| 8 (= 8/1) | 8 | 1 | 8 = 2²·2 | 2 | 2 | 2√2 |
| 2/3 | 2 | 3 | 6 = 1²·6 | 1 | 6 | √6/3 |
| 4/9 | 4 | 9 | 36 = 6²·1 | 6 | 1 | 2/3 ← `m = 1`, tidak ada radikal yang tersisa |
| 33 (= 33/1) | 33 | 1 | 33 = 1²·33 | 1 | 33 | √33 (dibutuhkan oleh Q1) |

**Dua korolari yang mengikuti aturan itu, dinyatakan eksplisit.**

1. **Kapan radikal runtuh.** Jika `m = 1`, jawabannya adalah rasional `s/b` — tidak ada radikal yang
   dicetak. Inilah kasus √(4/9) = 2/3, dan inilah sebabnya √16 dicetak sebagai `4`.
2. **Radikan negatif.** `a < 0` tidak dicakup di atas: dalam format Real ia adalah galat
   (`"Error: Non-real result"`, terukur), dan dalam format Complex ia meninggalkan aritmetika real
   sepenuhnya. Tanda tidak pernah masuk ke dalam radikal.

**Satu hal yang sengaja tidak dilakukan aturan ini: menggabungkan surd sejenis.** Di bawah aturan ini
`√2 + √8` adalah `√2 + 2√2`, bukan `3√2`. Penggabungan adalah penyederhanaan aljabar dan merupakan
tugas CAS (`simplify`), bukan tugas pemformat tampilan. Jika tampilan harus menggabungkan, itu
keputusan terpisah dan mesin yang berbeda (aritmetika penormal surd atas ℚ(√m)).

**Catatan prioritas.** Karena Q1 = B bergantung pada keluaran bernilai ℚ(√33), Q2 bukan lagi sekadar
pertanyaan pemformatan untuk simpangan baku — ia adalah fondasi aritmetika yang kini dipijak Q1.
Aturan yang dipilih di sini harus berlaku untuk `√33` di dalam vektor eigen maupun untuk `√15/3` di
samping simpangan baku.

---

## Q3. Bentuk akar — **DIPUTUSKAN: glyph radikal, pangkat n (menyimpang dari perangkat, disengaja)**

**Terukur (perangkat, mode Auto).**

```
8^(1/3)     → 2         eksak, tanpa titik
8^(2/3)     → 4         eksak
2^(1/3)     → 2^(1/3)   tetap simbolik, dicetak sebagai pangkat dengan pecahan bertumpuk
(-8)^(1/3)  → −2        basis negatif, penyebut ganjil → akar real
(-8)^(1/2)  → "Error: Non-real result"
```

**Keputusan.** Notasi akar di mesin memakai **glyph radikal**, bukan bentuk pangkat:

| Pangkat | Bentuk | Catatan |
|---|---|---|
| 2 | `√x` | sudah ada |
| 3 | `∛x` | baru |
| 4 | `∜x` | baru |
| n ≥ 5 | `ⁿ√x` | angka pangkat kecil di lekukan radikal |

Alasannya bukan matematis melainkan ergonomis: **keypad fisik punya tombol glyph akar**, jadi pengguna
mengetik akar lewat glyph, dan keluarannya harus terbaca dengan glyph yang sama. Konsistensi
masukan–keluaran lebih penting di sini daripada kesetiaan cetak.

**Penyimpangan yang disengaja, dicatat supaya tidak dilaporkan sebagai bug.** Perangkat mencetak
`2^(1/3)` — pangkat dengan pecahan bertumpuk — **bukan** `∛2`. Mesin kita akan mencetak `∛2`. Ini
satu-satunya tempat di mana keputusan pemilik produk mendahului pengukuran, dan alasannya tertulis:
tombolnya glyph.

**Yang tidak berubah: eksaknessnya tetap mengikuti perangkat.** `8^(1/3)` → `2` (eksak, tanpa titik),
`8^(2/3)` → `4`, `(-8)^(1/3)` → `−2`, `(-8)^(1/2)` → galat non-real. Jadi aturan eksaknya tetap
"eksak untuk pangkat q sempurna", hanya notasinya yang berbeda.

**Cacat yang harus diperbaiki, terlepas dari notasi:**

| Ekspresi | Perangkat | Mesin kita sekarang |
|---|---|---|
| `8^(1/3)` | `2` | `2.` ← salah |
| `2^(1/3)` | simbolik | `1.25992104989` ← salah, harus tetap simbolik (`∛2`) |

---

## Q4. Nilai trigonometri eksak — **DIPUTUSKAN: B (kelipatan 15°)**

**Terukur.** Radian `arcsin(1)` → π/2. Derajat dan gradian belum diukur; derajat `sin(30)` adalah 1/2 di mesin kita (cocok dengan tabel perangkat sejauh ini).

**Matematikanya.** Nilai eksak ada untuk sudut-sudut kelipatan 15° (dari √2, √3, √6) dan, secara terpisah, kelipatan 18° (dari rasio emas: sin 18° = (√5−1)/4). Tabel derajat kita saat ini hanya memuat keluarga seperempat putaran (0°, 30°, 45°, 60°, 90° beserta pencerminannya), yang mencakup sin/cos/tan kelipatan 30° dan 45°.

**Pertanyaannya.** Keluarga mana yang harus eksak?

| Cakupan | Menambahkan | Biaya |
|---|---|---|
| **A. Seperti sekarang** | kelipatan 30° dan 45° | tidak ada |
| **B. Kelipatan 15°** | sin 15° = (√6−√2)/4, dst. | tabel 24 entri per fungsi, tanda menurut kuadran |
| **C. Juga kelipatan 18°/36°** | sin 18° = (√5−1)/4, geometri pentagon | keluarga rasio emas, 20 entri lagi, dan nilainya berupa surd bersarang |

**Keputusan: B — kelipatan 15°.**

Alasan yang dipilih: **pengguna harus langsung mendapat hasil akhir.** Opsi C (18°/36°, keluarga rasio
emas) menghasilkan surd bersarang seperti √(58−18√5)/4, yang tidak lagi terbaca sebagai "jawaban
akhir" — untuk memakainya orang harus menyederhanakan sendiri, dan itulah pekerjaan bertahap yang
justru ingin dihindari dari sebuah kalkulator. Opsi A terlalu sempit: `sin(15°)` akan keluar sebagai
desimal padahal nilainya eksak.

**Cakupan yang harus ada:** nilai eksak untuk sin/cos/tan setiap sudut kelipatan 15° di 0°–360°,
dengan tanda menurut kuadran, dinyatakan dalam bentuk radikal menurut Q2. Contoh acuan:
sin 15° = (√6−√2)/4, cos 15° = (√6+√2)/4, tan 15° = 2−√3, dan nilai-nilai seperempat putaran yang
sudah ada.

**Yang tidak termasuk:** kelipatan 18°/36° (ditolak), dan radian eksak untuk sudut-sudut itu
(`sin(π/12)`), karena perangkat belum diukur di sana.

---

## Q5. Pembulatan: apakah half-up benar untuk bilangan negatif?

**Terukur.** `round(2.5, 0)` → `3.` dan **`round(-2.5, 0)` → `-3.`** — kedua sisi sudah diukur, jadi aturannya bukan lagi dugaan: **setengah menjauh dari nol**. `floor(1.2)` → `1.`, `ceiling(-1.2)` → `-1.`, keduanya mempertahankan penanda "aproksimasi"; masukan eksak tetap eksak.

**Matematikanya.** "Setengah menjauh dari nol" memberi round(−2.5) = −3; "setengah ke genap" (banker's) memberi −2; "setengah ke atas" (menuju +∞) juga memberi −2. Kasus positif tidak bisa membedakan ketiganya, jadi aturan pemecah-seri untuk seluruh mesin masih belum ditentukan.

**Keputusan: standar sekolah — `round(-2.5, 0)` → `-3.`**, sama dengan pengukuran perangkat. Mesin kita
sudah berperilaku begitu (`round_rational`), jadi tidak ada pekerjaan tersisa.

**Satu catatan penamaan, supaya tidak salah implementasi nanti:** hasil `-3` adalah **setengah
menjauh dari nol** (round half away from zero). Istilah "round half up" secara harfiah berarti menuju
+∞, yang akan memberi `-2`. Yang dipakai di sini — dan yang cocok dengan perangkat — adalah menjauh
dari nol, dan itulah yang tertulis di kode.

---

## Q6. Dua butir tanpa muatan matematis

- **Operator konversi `▶`.** `1_m▶_ft` → 3.28084·_ft. Satuan sudah dimodelkan secara dimensi; ini hanya operator untuk di-parse. **Tidak perlu keputusan**; sudah terjadwal sebagai pekerjaan biasa.
- **Sufiks transpos `T`.** `[1,2;3,4]^T` menghasilkan "Invalid data type"; ketukan tombol yang berfungsi belum diukur. **Butuh satu klik katalog, bukan keputusan.**

---

## Ringkasan yang diminta

| # | Pertanyaan | Menghambat |
|---|---|---|
| 1 | **Diputuskan: B** — eksak, tanpa normalisasi. Sisa: aturan tanda, dan galat untuk matriks defektif — **keduanya tertunda menunggu jawaban ahli matematika (ditanyakan 2026-12-03)** | `eigVl`, `eigVc` |
| 2 | **Disetujui** — aturan lengkap dengan definisi variabel, tanpa penggabungan surd | `stDevSamp`, `stDevPop`, tampilan √, dan Q1 |
| 3 | **Diputuskan: glyph radikal `√ ∛ ∜ ⁿ√`** (menyimpang dari perangkat, disengaja — tombol keypad berupa glyph). Eksakness tetap mengikuti perangkat | `^` eksponen rasional, parser, printer |
| 4 | **Diputuskan: B** — eksak untuk setiap kelipatan 15°, supaya pengguna langsung dapat hasil akhir | mode derajat/gradian |
| 5 | **Ditutup**: setengah menjauh dari nol, terukur di kedua tanda | — |
| 6 | — tidak ada — | `▶` (bisa ditulis), `T` (perlu diukur) |

Selain itu, semua hal di pustaka sudah beres dan terkirim: 82 fungsi, 234 fixture emas, 93 tes, dengan nama dan aritas diambil dari katalog perangkat sendiri, bukan ditebak.

---

## Setelah keputusan ini — apa yang terbuka, dan urutannya

Q2, Q3, Q4 dan Q5 sudah tertutup; yang tersisa bukan lagi pertanyaan matematis, melainkan pekerjaan —
**kecuali dua sub-butir Q1 yang tetap butuh keputusan**.

**Pekerjaan, menurut ketergantungan dan biaya.**

| # | Pekerjaan | Berasal dari | Biaya |
|---|---|---|---|
| 1 | `8^(1/3)` → `2` eksak, dan `2^(1/3)` tetap simbolik | Q3 (terukur) | **selesai** — `power` mengambil akar q sempurna secara eksak dan menyisakan sisanya sebagai `Expr::nth_root`; pencetakan `∛ ∜ ⁿ√` ikut selesai |
| 2 | Komentar penamaan `round`: setengah **menjauh dari nol**, bukan "half up" | Q5 | **selesai** — `round_rational` sudah menulisnya; yang dikerjakan adalah mengisi baris 1–3 lembar oracle |
| 3 | Lexer + printer untuk glyph `∛ ∜ ⁿ√` | Q3 (keputusan) | **selesai** — printer dan lexer sama-sama membaca dan menulis `∛ ∜ ⁿ√`, dan `∛8` mengevaluasi eksak |
| 4 | Aritmetika surd atas ℚ(√m) + bentuk normal radikal `√(a/b) = (s/b)·√m` | Q2 (disetujui) | **selesai sejauh yang dibutuhkan** — bentuk normalnya ada di `radical_parts`, dan `√(5/3)` dicetak `√15 / 3`. Tipe surd umum multi-suku **tidak** dibangun: nilai trigonometri dirakit langsung, dan nilai eigen 2×2 hanya butuh `p + q√m` (lihat `eigen.rs`) |
| 5 | Tabel trigonometri eksak untuk setiap kelipatan 15°, tanda menurut kuadran | Q4 (keputusan) | **selesai** — 24 kelipatan 15° dalam derajat dan gradian, `sin(15)` → `(√6 - √2) / 4`, `tan(15)` → `2 - √3` |
| 6 | `eigVl` / `eigVc` eksak, vektor tanpa normalisasi | Q1 = B | **selesai untuk 2×2 berisi bilangan bulat** — matriks lebih besar dan entri bukan bulat masih ke sistem aljabar. Dua sub-keputusan yang tertunda diimplementasikan seperti yang tertulis, masing-masing ditandai `pending:` di kode |

**Urutan yang disarankan: 1 → 2 → 3 → 4 → 5 → 6 — keenamnya kini masuk.** Butir 4, 5 dan 6 mendarat
dalam satu pass: bentuk normal radikal di bawah, tabel lima belas derajat di atasnya, lalu data eigen 2×2.
Apa yang *tidak* dibangun, dan alasannya, tercatat per baris di atas.

**Dua sub-butir Q1 yang masih butuh keputusan matematis — TERTUNDA, ditanyakan 2026-12-03, jawaban
ditunggu besok.**

Keduanya tidak menghambat butir 3–5; keduanya hanya menghambat butir 6 (`eigVl`/`eigVc`), yang toh sudah
terhambat butir 4.

1. **Aturan tanda vektor eigen.** (4, 3+√33) dan (−4, −(3+√33)) sama-sama sah. Usulan yang tertulis di
   Q1: komponen non-nol pertama positif, setelah penskalaan rasional positif terkecil yang menghapus
   penyebut.
2. **Galat untuk matriks defektif.** Perangkat diam-diam mengembalikan kolom kembar plus derau
   `1.E-15`; itu artefak floating-point, bukan jawaban. Perlu dipilih galat yang mana, dan apakah
   vektor eigen tergeneralisasi (rantai Jordan) di luar cakupan. Usulannya: `"Error: Matrix is not
   diagonalisable"` dari `eigVc`, sementara `eigVl` tetap menjawab daftar berulangnya.

**Yang juga masih terukur-kurang (bukan keputusan):** kunci tombol `T` (transpose) yang sebenarnya, dan
`convert()` bentuk fungsi — keduanya menunggu satu sesi katalog, bukan keputusan.
