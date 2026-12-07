# WONO PETENG — Chapter 1: Pos Sektor IV (Enhanced Edition)

Game horor psikologis 3D *first-person* bernuansa tugas polisi hutan Indonesia yang dibangun dengan **Rust + Bevy 0.15**.

## Cara Menjalankan

1. Ekstrak file ZIP ini dan buka terminal di dalam folder `wono_peteng_chapter1_enhanced`.
2. Jalankan perintah berikut:
   ```bash
   cargo run --release
   ```

## Kontrol Permainan

- **`Spasi` / `Klik Kiri`:** Lanjut membaca pesan SMS cutscene awal.
- **`Enter` / `H`:** Menurunkan HP & memulai tugas / membuka-tutup HP (SMS & Daftar Tugas).
- **`Klik Kiri` (saat bermain):** Mengunci kamera mouse (`Esc` untuk melepas).
- **`W A S D` + `Shift`:** Berjalan & lari ringan menyusuri rumah dinas serta kontur bukit hutan.
- **`E`:** Membuka/menutup pintu berpanel dengan gagang kuningan, membaca Buku Log Patroli di meja ruang tamu, dan menyalakan genset di halaman belakang.
- **`F`:** Menyalakan/mematikan senter di tangan kanan Bima.
- **`C`:** Mengangkat HP di tangan kiri Bima ke mode **Kamera Bukti**, lalu tekan **`C`** atau **`Klik Kiri`** untuk memotret genset yang sudah menyala, dan tekan **`Enter`** untuk mengirim laporan ke Pak Hendra.

## Mengganti Aset dengan File `.glb` Sendiri

Secara bawaan game langsung berjalan dengan aset 3D organik & tekstur PBR prosedural. Jika Anda ingin menimpa model tertentu dengan file `.glb` buatan sendiri, cukup taruh file dengan nama berikut di dalam folder `assets/models/`:
- `assets/models/genset.glb`
- `assets/models/radio_ht.glb`
- `assets/models/pine_tree.glb`
