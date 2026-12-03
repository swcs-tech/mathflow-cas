Ini bentuk konkretnya. Ada dua hal yang masih butuh "ya".

1. ATURAN TANDA VEKTOR EIGEN EKSAK

Kalau vektor eigen disimpan eksak (bukan desimal), tiap vektor punya dua
wajah: v dan −v sama-sama benar. Contoh matriks [1 2; 3 4]:

  nilai eigen : (5−√33)/2  dan  (5+√33)/2
  vektor eigen: kolom (4, 3−√33) dan (4, 3+√33)
                ≈ (4, −2,7446) dan (4, 8,7446)

Tapi tergantung cara menghitungnya, vektor yang sama bisa keluar sebagai
(−4, −(3−√33)). Isinya sama, tulisannya beda. Supaya hasil tidak berubah-
ubah, usulan saya satu aturan tetap:

  (a) skala dengan bilangan rasional positif terkecil yang menghapus
      penyebut, lalu
  (b) kalau komponen pertama yang bukan nol masih negatif, kalikan seluruh
      vektor dengan −1.

Contoh penerapannya:
  •  [1 2; 3 4] → (4, 3−√33) dan (4, 3+√33): tidak berubah, komponen
    pertama sudah positif
  •  [2 3; 1 4] → hasil mentah (−3, 1) → jadi (3, −1)
  •  [2 0; 0 3] → (1, 0) dan (0, 1): di vektor kedua komponen pertama nol,
    jadi yang diperiksa komponen kedua — harus positif

Pertanyaan: setuju aturan (a)+(b) ini, atau biarkan tandanya apa adanya
(hasil bisa berubah antara v dan −v, tapi tidak salah secara matematis)?

2. MATRIKS DEFEKTIF

Contoh [1 1; 0 1]: nilai eigen 1 (dobel), tapi vektor eigennya cuma satu
arah, yaitu (1, 0). Jadi tidak ada basis vektor eigen yang bisa dibentuk.
Kalkulator TI tidak melaporkan ini sebagai kesalahan — dia diam-diam
mengembalikan:

  [1.   −1.   ]
  [0.   1.E-15]

Perhatikan 1.E-15 itu: nol versi komputer, sisa pembulatan. Kolom kedua
sebenarnya arah yang sama dengan kolom pertama, cuma diberi noise. Kalau
angka itu ditampilkan, pengguna mengira punya dua arah bebas padahal cuma
satu.

Usulan saya: untuk kasus ini eigVc berhenti dengan pesan galat, bukan
mengeluarkan angka. Pilihannya:

  A. "Error: Matrix is not diagonalisable" — mengikuti gaya pesan
     perangkat yang sudah ada
  B. teks lain yang Ibu mau
  C. tiru perangkat apa adanya (kolom kembar + 1.E-15) — tidak saya
     sarankan

Satu hal yang perlu dipastikan: untuk matriks yang sama, eigVl tetap
menjawab {1, 1} (daftar nilai eigen memang tidak butuh basis). Yang galat
hanya eigVc. Betul begitu?

Catatan: spektrum kompleks sudah otomatis galat ("Error: Non-real result",
sudah terukur di perangkat), jadi di situ tidak ada yang berubah. Vektor
eigen tergeneralisasi (rantai Jordan) saya usulkan di luar cakupan — kalau
Ibu mau itu ikut, biayanya beda jauh, jadi lebih baik diputuskan terpisah.

Kalau mau lihat langsung di kalkulatornya, saya bisa kirim tangkapan
layar untuk tiap contoh di atas.