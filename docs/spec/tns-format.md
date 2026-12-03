# The `.tns` container, as measured

Measured on a **Calculator document saved by TI-Nspire CX CAS Student Software
5.4.0.259**, sample kept at `fixtures/oracle/tns/session1.tns` (2227 bytes, two
entries). Every number below is read off that file, not from a manual.

## How to make more samples

`File > Save As` in the Student Software opens **its own** file chooser, and typing
an absolute Windows path into its *File Name* field does nothing useful: the file
lands in `nspireFolderPath`, which the app keeps in
`%APPDATA%\Texas Instruments\TI-Nspire CX CAS Student Software\preferences.properties`
(`D:\Documents\TI-Nspire CX` on this machine). Save with the default name, then
copy the file here. `recentDocument1` in the same file names the last document
saved, which is the quickest way to find it again.

## Layout

```
offset 0    2a 54 49 4d          "*TIM"          u32
offset 4    4c 50                "LP"            u16
offset 6    30 36 30 31          "0601"          four ASCII digits, the format version
offset 10   ...                  first local header, WITHOUT its PK signature
```

The first entry's local header carries the `*TIM` magic where its `PK\x03\x04`
would be; every later entry has the usual signature. Then the file is ordinary
ZIP structure — with two differences from a normal ZIP:

- **No end-of-central-directory record.** The file simply stops after the central
  directory. A reader cannot lean on ZIP tooling that looks for `PK\x05\x06`;
  `unzip` and Python's `zipfile` both refuse the file.
- **`method 13`** is TI's own marker. It is not one of the standard methods (8
  deflate, 12 bzip2, 14 LZMA), and it means "encrypted".

A local header's fields are the standard ones, with the DOS date as one 4-byte
field rather than two 2-byte ones:

| Offset from the header start | Size | Field |
| --- | --- | --- |
| 0 | 2 | version needed (20) |
| 2 | 2 | flags (0) |
| 4 | 2 | method (13, 8 or 0) |
| 6 | 4 | DOS date |
| 10 | 4 | CRC32 |
| 14 | 4 | stored size |
| 18 | 4 | uncompressed size |
| 22 | 2 | name length |
| 24 | 2 | extra length |
| 26 | name length | name, ASCII |
| … | extra length | extra field (zero in the sample) |
| … | stored size | the payload |

## What the sample contains

| Entry | method | stored | uncompressed | header CRC | payload bytes |
| --- | --- | --- | --- | --- | --- |
| `Document.xml` | 13 | 517 | 1174 | `0x42E67477` | 48..565 |
| `Problem1.xml` | 13 | 1482 | 12339 | `0x390CE09C` | 607..2089 |

The central directory starts at **2089** and the file ends at **2227**, which is
how the parse is checked: the two payloads plus the header chain account for the
file exactly.

## The payload algorithm — **solved** (2026-12-04)

Decompiled from `lib/phoenix.dll` (Ghidra 11.0.3 headless; the writer is the
`..\..\zip\src\zipfile.c` + `..\..\..\documentmanager\src\savedoc.c` code path) and
verified by driving the DLL's own routines through `ctypes`.

### The 40-byte key header

Every `method 13` payload begins with **40 bytes** that are a self-describing key
header, 3DES-EDE-**ECB encrypted** with three fixed master keys:

```
K1 = 79 C4 E0 F4 5E EF 7A 5B
K2 = 70 13 7A 57 C2 FD 3D 2C
K3 = C2 70 7C C1 AD 2F 15 75
```

`E_{K1,K2,K3}("TIEN0100") = 0F CE D8 D2 81 06 86 5B` — which is exactly the constant
first eight bytes of every payload, and why they never change between saves. Decrypted,
the header is:

| Offset | Size | Meaning |
| --- | --- | --- |
| 0 | 8 | `"TIEN0100"` (the identifier the reader checks) |
| 8 | 4 | block count, `1024` in every sample (the keystream cache size) |
| 12 | 4 | **seed**, a fresh 32-bit counter base per save |
| 16 | 21 | **key material** — three 7-byte DES keys back to back |
| 37 | 3 | padding |

The three master keys are produced at runtime by `FUN_180a86d40`; calling it through
`ctypes` returns exactly the bytes above, and they are the same on every run because
they are derived from a constant in the binary (the licence text).

### The body keystream

The rest of the payload is XORed, 8 bytes at a time, with

```
keystream[i] = 3DES-EDE( 00 00 00 00 || LE32(seed + i) )      i = 0 .. blocks-1
```

using three DES keys taken from the header's 21 bytes of key material at strides of
7, with the local `des_set_key` variant's bit packing. The counter wraps at `blocks`.
This is structurally Luna's scheme — the fix is that the counter **base is stored**
in the header and **the keys are generated per save**, which is why the published Luna
constants cannot decode a 5.4 file.

### Verified

Driving `FUN_180a87650` (allocate) → `FUN_180a873f0` (parse header) → `FUN_180a867a0`
(decrypt) on `session1.tns` yields, for `Document.xml`:

```
TIXC0100-1.0?><doc ver="1.0"><properties><product>…<platform>…<swver>…SE CAS Win …
```

i.e. the document XML, through the `TIXC` text format. The header check passes, so the
master keys and the header layout are confirmed end to end.

### What is still open

- **The `des_set_key` bit packing.** The local DES takes keys in a shifted,
  "packed" 8-byte form (`FUN_180a86d70`), not a standard key with parity bits, so a
  Rust port must reproduce that mapping or derive it empirically. The DLL-as-oracle
  harness makes this a measurement, not a guess.
- **The reader-side entry points**, for the next pass: `FUN_1808e9ae0` is the
  *inflate* (it owns zlib's `"header crc mismatch"` and the window state), while
  `FUN_1808e7bb0` is the writer's *deflate*; `FUN_1808e1e20` is the `TIXC` state
  machine that rewrites `<?xml version="…" encoding="UTF-8" ?>` into `TIXC0100-…`
  on the way in, so its inverse is what expands a document on the way out.
- **The `TIXC` text layer.** The decrypted body deflates to 687 bytes starting
  `TIXC0100-1.0?><doc …` but the ZIP header claims 1174 bytes and a different CRC, so
  the ZIP `uncompressed_size`/`crc32` apparently describe the **expanded** XML rather
  than the deflate output. `luna.c`'s `escape_unicode` / `reformat_xml_doc` are the
  reference for that expansion, and they are already downloaded at `.oracle/luna.c`.

## The payload is randomised per save (measured)

Two saves of the **same** document, a second apart, are kept as
`fixtures/oracle/tns/same-content-{a,b}.tns`. Their `Document.xml` entries agree
on everything the header carries — same CRC (`0x42E67477`), same stored size
(517), same uncompressed size (1174) — and disagree from the ninth stored byte
onwards.

Two conclusions, and they are strong:

- **The header CRC is the CRC of the *plaintext*.** Identical CRCs on different
  ciphertexts is a 2⁻³² coincidence otherwise. So a reader has a ready-made
  oracle: a correct decode satisfies `crc32(inflate(payload)) == entry.crc32`.
- **The obfuscation is reseeded on every save.** Same plaintext, different bytes,
  so no fixed keystream exists. This is why an implementation of the published
  Luna scheme cannot work here, however faithful it is.

The only non-payload field that changes between those two saves is the **DOS
time** (and, for `Problem1.xml`, the content-derived CRC and sizes). So the seed
is either that time or something not stored in the header at all. It is *not* the
time under any of the eight mappings tried (raw DOS word, seconds, Luna's base
added/xor/subtracted, the document CRC, the uncompressed size, zero): each
produced 1–3 matching bytes out of 509, i.e. chance.

## The payload is not solved yet

`study-calc-tns` reads the container and stops there. What is known:

- The payload is **not** plain deflate: `zlib` fails on it at every offset, with
  every window size, so it is compressed *and* transformed.
- The **first eight bytes of every entry are identical**
  (`0F CE D8 D2 81 06 86 5B`) — the same eight bytes that begin the constant
  `TIEN_CRYPTED_HEADER` in `luna-nspire`, the public writer for Notes/Lua
  documents. So the scheme is in that family, but the rest of luna's constant does
  **not** appear in our file: bytes 8 onwards differ, so a 5.4 Calculator document
  is not laid out exactly as luna lays out a Notes document.
- luna's published scheme (raw deflate, then XOR with `3DES-EDE-ECB` of a counter
  block, three published keys) **does not decode this file**. The implementation was
  checked against Luna's own C: both produce the keystream
  `5c8a8713eb07f05d745329c3ee6a1872`, so the cipher is not the suspect. An
  exhaustive grid over payload skip `0..40` × keystream block `0..8`, per-entry
  restart, produced only 11/3/3-byte false positives.
  **Correction, recorded so nobody chases it:** luna's embedded
  `default_processed_document_xml` is *not* a doccrypt vector — it is stored
  verbatim by `add_processed_file_to_tns`, so an earlier note claiming "even luna's
  own constant fails" was meaningless.
- **The Java layer does not do this.** `lib/docfw.jar` (2213 classes) contains no
  document cipher: the only `javax/crypto` references are student-password code. So
  the obfuscation lives in the native side (`phoenix.dll` / the exe), which is the
  expensive route.
- The header CRC is **not** the CRC of the stored bytes (`0x42E67477` against
  `0x9D26A53D`). What it covers — the plaintext, or something in between — cannot
  be settled before the payload is readable.

## Native triage: `lib/phoenix.dll` is the writer

Static triage of the install (all measured, no disassembler needed):

| Question | Answer |
| --- | --- |
| Which binary writes `.tns`? | `lib/phoenix.dll`, 21.2 MB — the only non-JavaWebKit binary containing `*TIMLP`, `TIXC`, `<?xml version="`, the minizip source path `..\..\zip\src\zipfile.c` and zlib's own error strings ("incorrect header check") |
| Are Luna's three DES keys there? | **no** — none of the three 8-byte keys, and not `0x6FE21307` either. 5.4 changed the scheme, not just the seed |
| Is it the classic DES implementation? | **no** — the libdes/OpenSSL `DES_SPtrans` table, Eric Young's `SP1`, the `pc1`/`pc2` permutations and the AES S-box are all absent |
| OS crypto? | no — `CRYPT32` is imported for `CertGetNameStringA` only, `ADVAPI32` for two registry calls |
| Where does the per-save variation come from? | the **DOS time**, and nothing else: the two saves differ *only* in that field outside the payloads, central directory included |
| Any structure in the keystream difference? | none — `C_a ⊕ C_b` over `Document.xml` (identical plaintext) has no period at 1…128 bytes and 219 distinct byte values in 509 |

So the payload transform is a deterministic function of (plaintext, DOS time) using a
primitive whose tables are not in the binary, and the keys are unknown. Reading that
code needs a decompiler: the disassembly has to be followed from the `*TIMLP`
reference (five xrefs found at `0x1808E35C9`, `0x1808E36AA`, `0x1808E39ED`,
`0x1808E4427`, `0x180724703`) into the payload path.

### The two ways forward

1. **Writer first.** Write a `.tns` ourselves — our container writer plus Luna's
   verified scheme plus a Notes-page XML template from `luna.c` — and ask the
   Student Software to open it. If it does, P5's writer is solved *without* reading
   5.4's payload, and the file we wrote becomes a **known plaintext** the moment the
   software re-saves it: `keystream = C ⊕ deflate(our xml)`, which is the whole
   cipher in one step.
2. **Native reverse engineering** of `phoenix.dll` / the exe. Last resort: it is the
   only remaining path if (1) fails, and it is disproportionate for a v1 feature.

Until one of those lands, P5's reader is container-level only, and the writer is
not started — writing a file the device cannot open would be worse than reading
half of one.

## What the crate does and does not do

- **Does**: `study_calc_tns::read` → version, entry names, methods, sizes, CRCs and
  the byte range of every payload; typed errors for a missing magic, a truncated
  file and an unexpected signature.
- **Does not**: decrypt or inflate a payload, and does not write a container.
  `docs/spec/functions.md`'s rule applies here too — the gap is stated rather than
  left to surprise a caller.
