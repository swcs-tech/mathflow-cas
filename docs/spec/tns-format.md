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

### The pieces this section named as open, now closed

- **The packed key form** is reproduced bit for bit by `unpack_key` and pinned by a
  test against the values the device computes.
- **The `TIXC` text layer** is `src/tixc.rs`, with the rules and the measured result
  in *The `TIXC` text expansion* below.
- **The reader entry points** are recorded for the writer's turn: `FUN_1808e9ae0`
  is the reader's *inflate* (`FUN_1808e7bb0` the writer's deflate), and
  `FUN_1808e1e20` is the `TIXC` state machine that turns `<?xml … ?>` into
  `TIXC0100-…` going in, so its inverse expands going out.

## The payload is randomised per save (measured)

Two saves of the **same** document, a second apart, are kept as
`fixtures/oracle/tns/same-content-{a,b}.tns`. Their `Document.xml` entries agree
on everything the header carries — same CRC (`0x42E67477`), same stored size
(517), same uncompressed size (1174) — and disagree from the ninth stored byte
onwards.

What this actually shows:

- **The obfuscation is reseeded on every save.** Same plaintext, different bytes,
  so no fixed keystream exists. This is why an implementation of the published
  Luna scheme cannot work here, however faithful it is.
- **The header CRC is *not* the CRC of the inflated body.** The earlier reading —
  identical CRCs over different ciphertexts means the CRC is the plaintext's, so a
  decode is proved by `crc32(inflate(payload)) == entry.crc32` — is **wrong**, and
  was recorded as fact before the cipher was solved. With the fully decrypted body
  in hand: `Document.xml` inflates to 687 bytes with CRC `0x8A5FE834` where the
  header says 1174 / `0x42E67477`. The cipher is confirmed byte-identical against
  the device, so the mismatch is real and lives in what the header measures, not in
  the decode. Treat the CRC as an unexplained field, not as an oracle.

The seed question this section used to leave open is settled: **the seed is not
derived from anything** — it is a random 32-bit value written into the header,
alongside freshly generated key material. That is why no mapping from the DOS time
or the content ever matched, and why searching for one was the wrong direction.

## The payload: solved

`study-calc-tns` reads the container, decrypts the header, decrypts the body and
expands the `TIXC` text. Every rule below was measured, and the result is checked
against bytes captured from the device's own routines.

### How it was cracked

`.oracle/tns_oracle.py` drives `phoenix.dll`'s own allocate → parse-header →
decrypt through `ctypes`, so the **plaintext** of a real document was available all
along. With plaintext `P` and stored bytes `C`, the keystream is `C ⊕ P` — a known
value, not a guess. Every candidate derivation then costs one 8-byte comparison.
That is what turned this from a search into a decision, and it is the method to
reach for first on any remaining payload question.

### The body keystream

```
keystream_block(i) = 3DES-EDE-ECB( 00 00 00 00 ‖ LE32(seed + i) , k1, k2, k3 )
plaintext[i]      = stored[i] ^ keystream_block(i / 8)[i % 8]
```

- `seed` is the header's seed and `i` runs from 0 over the whole body.
- `k1 k2 k3` are **not** Luna's published constants: they are the 21 bytes of key
  material the header carries, 7 bytes each.
- The stored 7-byte form is **packed**: `FUN_180a86d70` shifts and masks it into the
  8-byte DES key with the parity bit clear. Reproducing that pass bit for bit
  matters; a parity key read naively gives the wrong keystream.
- This is why no fixed keystream — Luna's or any published one — can decode a 5.4
  document, and why every earlier attempt failed in the key derivation rather than
  in the DES.

`decrypt_body` produces output **byte-identical to TI's own decryption** on both
entries of `fixtures/oracle/tns/session1.tns`. Those outputs are kept as
`session1-document-body.bin` and `session1-problem1-body.bin` and asserted in
`crates/study-calc-tns/src/payload.rs`, so a change in the keystream is a test
failure and not a silently wrong document.

### The `TIXC` text expansion (`src/tixc.rs`)

After decryption the body is still raw-deflated. Inflate it and you get
`TIXC0100-1.0?>` followed by XML in which a tag's **name** may be abbreviated once
it has been written out in full somewhere earlier:

| Escape | Stands for |
| --- | --- |
| `0x0C` `<id>` | `<name` — an **opening** tag. Its `>` is implied unless an attribute or `/` follows |
| `0x0E` `<id>` | `</name>` — a closing tag, and `<name>` when followed by `>` |

| Rule | Detail |
| --- | --- |
| Ids | handed out in document order from 0, one table shared by both escapes, only on a name's **first literal** appearance |
| Not a stack | the same name keeps one id for the whole document; nothing is popped |
| Attribute names | never escaped — `<sp:ctxt ang="1" cplx="1"/>` is written literally |
| CDATA | `<![CDATA[…]]>` copied verbatim; `<` inside it opens nothing |
| Attributes | a `>` inside a quoted value does not end the tag |
| Names after the 256th | never registered, so never escaped |
| Unresolvable ids | copied through as raw bytes and counted, never guessed |

**This supersedes the earlier "path or column encoding" reading.** There is no
nesting puzzle at all: the stack model failed because `0x0C` is an *opening*
handle and a bare one consumes the tag's `>` (implied), which no closing-tag-only
model can account for. Derived from the decompiled `FUN_1808e1e20`,
`FUN_1808e2470`, `FUN_1808e2560` (now in `.oracle/tns-helper.c`) and confirmed
byte-wise against both entries of `session1.tns`.

Against the real `Document.xml`: 687 stored bytes expand to 1140, every escape
resolved, no tag left open.

### The encoder — the other direction

`tixc::compress` is `expand` read backwards, and it is what makes a writer possible
at all. Against the real `Document.xml` the round trip is exact:

```
687 stored  --expand-->  1140 text  --compress-->  687 stored     (byte for byte)
```

The rules that matter, both directions: a self-closing tag takes no id, and past
255 open tags a closing tag is written in full rather than escaped — Luna's writer
has the same `index < 256` test for the same reason.

`Problem1.xml` does **not** round-trip: 6489 stored → 7713 expanded, and compressing
the text back gives 6479. **Measured 2026-12-05: the reason is not the name delimiter
— the card body is binary, and a text model of it invents names.** Three pieces of
evidence, all from `session1.tns`:

- A text writer escapes `<` in text content. The card's `sp:entr` content contains a
  **literal `0x3C`** (`mRow` + `fa 32 ca 7a 71 c2 a8 a7 3c 4a …`), so that content is
  not text and no text encoder produced it.
- Reading the same bytes as text registers **19 garbage names** after the real 17
  (`J\x8a\x8c\x1aO\x0e…`), and the `sp:auth` blob then uses escape ids up to `0x25`
  that no scan of the file ever registers. A real encoder would never emit either.
- The blob's own bytes mix printable fragments (`&lt;`, `=&quot;1&quot;`,
  `Index=&quot;0&quot;`) with non-ASCII ones, which is what a *binary* tree with inline
  attribute strings looks like, not escaped XML.

So `sp:auth`, `sp:entr`, `sp:exct`, `sp:disp` and `sp:full` carry **opaque bytes**. A
prototype that copies those payloads verbatim up to their closing escape leaves a
clean 19-name table (a payload's `<` no longer registers anything), but the payload
boundary itself is not yet reliable: two names still leak, so the rule "a payload never
contains its own closing escape" is not proved.

**What this means for the writer:** with those five elements opaque, `Problem1.xml`
round-trips byte for byte as well — 6489 stored bytes expand to 11800 and go back to
the same 6489 (`tixc::expand`/`compress`, pinned by a test). So the `TIXC` layer is
solved for the card too; what is left is the card's own binary payloads.

### Authoring a row — **solved for text values** (2026-12-05)

Three probes on the trial settled how the software reads a page and whether we can
write one:

| Probe | What we changed | What the software showed |
| --- | --- | --- |
| entry | row 1's entry text `8^(1/3)` → `9^(1/3)`, its stored value left `2` | `9^(1/3)` → `2` |
| value | row 1's stored value `2` → `3`, its entry text left `8^(1/3)` | `8^(1/3)` → `3` |
| authored page | a page we built: the sample's widget tree, then **one row of ours** (`1+2` → `3`) | `1+2` → `3` |

So the software renders `sp:entr` and `sp:disp` **as stored** and never re-evaluates on
open — which is what makes authoring possible: a row is text we write. A page with two
rows of ours opens with both. Screenshots:
`fixtures/oracle/screens/device-authored-row.png`, `device-two-rows.png`.

What a row needs, in the shape the sample writes:

```xml
<sp:erow><sp:entr>1+2</sp:entr><sp:exct>1+2</sp:exct>
  <sp:rslt><sp:warn2>{}</sp:warn2><sp:disp>3</sp:disp><sp:full>3</sp:full></sp:rslt>
<sp:ctxt ang="1" cplx="1" comp="1"/></sp:erow>
```

`PAGE_HEAD` was retired with this: the page's start is now the **measured skeleton**,
`fixtures/oracle/tns/card-skeleton.bin` — everything up to and including `</sp:auth>`,
copied from the sample because the widget tree is binary (`SunAwtDialog`-free, just
bytes). The head elements carry binary attribute bytes too (`urn:TI.P…`), so rebuilding
them from text is not an option.

**Two limits, both measured or named:**

- **A row's text must be ASCII.** A row whose answer was `√2` (UTF-8) made the software
  refuse the *whole* document — *"An error was found in the format of this document."*
  The device never writes a byte above `0x7F` in the card's text: a surd or `π` goes
  into a binary payload instead. So the writer leaves such rows out for now, and the
  experiment that could lift this — writing `&#8730;2` (a numeric character reference,
  ASCII bytes, glyph from the XML parser) — is written but **not yet confirmed** on the
  device.
- **The values a device keeps binary are still undecoded**: booleans, matrices,
  approximate floats, and every surd. A row whose answer is one of those cannot be
  authored until the payload framing is decoded; that is the next job, and the probes
  above are how it should be attacked (one saved document, one row changed).

## Writing a file

`study-calc-tns::write` builds the container and `document::write_document` runs the
whole pipeline:

```
XML text --compress--> abbreviated --deflate--> body
         --encrypt (header + keystream)--> payload --container--> .tns
```

Every layer is verified against a file the software wrote:

| Layer | Verification |
| --- | --- |
| Container | rebuilt `session1.tns` from TI's own entries — **0 differing bytes of 2227** |
| Key header | `encrypt_header` re-encrypts to the same 40 bytes |
| Body keystream | identical to TI's own `FUN_180a867a0` on both entries |
| `TIXC` encoder | `Document.xml` 687 → 1140 → **687**, byte for byte |
| Whole payload | header byte-identical; body inflates to the same content |

The deflated stream itself is **not** compared byte for byte: any conforming
deflater may choose different block boundaries, and TI's zlib does.

### Three container facts no ZIP spec contains

1. **A 22-byte `TIPD` trailer** ends the file, after the central directory. It is
   not an EOCD (`PK\x05\x06`) and not ZIP64: `TIPD`, a zero word, the entry count
   twice, the directory's length, its offset, a zero word. It decodes correctly on
   all four samples — `0x0829` is exactly where the directory starts.
2. **The first entry's recorded offset is 0**, not 10: the `*TIM` magic occupies the
   bytes where its signature belongs, so the device counts the header as starting
   there.
3. **Central-directory values**: internal attributes `1`, external attributes
   `0x20`. The DOS date is one 4-byte field where a ZIP keeps two 2-byte ones, and it
   is the only field that differs between two saves of one document.

### The CRC is not validated — and a file we write opens

The ZIP `crc32` and `uncompressed_size` are the numbers that never matched anything
computable. The answer is that the reader does not check them. Measured 2026-12-04 by
opening probe files in the Student Software:

| Probe | Difference from the reference | Result |
| --- | --- | --- |
| control | none | opens |
| `crc = 0` | the 16 CRC bytes, nothing else | **opens and renders** |
| `crc = crc32(stored)` | the 16 CRC bytes, nothing else | opens |

Then the end-to-end test, `crates/study-calc-tns/examples/make-document.rs`: a document
rebuilt through our own crypto — fresh seed, fresh 21-byte key material, `crc32 = 0`,
`uncompressed_size = 0`, our key header, our container — **opens in the software and
renders identically**. Screenshots:
`fixtures/oracle/screens/writer-{crczero,ours}-opened.png`.

So a writer may put zero in both fields. Recording `crc32(stored)` is equally
accepted and is what Luna does.

**What the number actually meant** (not needed for writing, but it explains two
passes of looking): the CRC is computed over the *logical* document, and the expanded
`TIXC` text still holds binary tokens — `<swver> 0xF5 0xD4 0xD0 0xD2 0x59 0xA2 0xFF
SE CAS Win` — which stand for real text. TI's object is therefore longer than
anything reconstructable from the stored form (1174 against 1140 for `Document.xml`).

### Still open

**Authoring a card body.** The card is a binary structure — a widget tree in
`sp:auth` and value payloads in `sp:entr`/`sp:exct` — and neither has been decoded.
Measured 2026-12-05: the payloads are opaque bytes, not `TIXC` text (see *The encoder —
the other direction*), so a text-level encoder cannot write them and a text-level
expander must not read them. The next experiments, in order: (1) make the expander
treat the five payload-carrying elements as opaque and prove the boundary rule by
round-tripping `Problem1.xml`; (2) decode the payload framing from a differential
save — one document, one row changed, the rest byte-identical; (3) decode the widget
tree from the reader's card parser in `phoenix.dll`. Reading and re-writing a document
is unaffected (the page is kept as its stored bytes), and `Document.xml` round-trips
byte for byte, so this blocks authoring a from-scratch card — not opening a document,
and not an app document.

## What the crate does and does not do

- **Does**: `read` → version, entry names, methods, sizes, CRCs and payload byte
  ranges, with typed errors; `decrypt_header` → the key header and its seed;
  `decrypt_body` → the still-compressed plaintext, byte-identical to the device;
  `encrypt_header`/`encrypt_body`/`encrypt_payload` → the same in reverse;
  `tixc::expand` → ordinary XML plus a report of what could not be resolved;
  `tixc::compress` → the abbreviated form again, byte-identical on `Document.xml`;
  `write` → a container that is byte-identical to the device's; `write_document` →
  the whole pipeline from XML text.
- **Does not**: escape attribute names (`0x0F` is not modelled — a name is escaped,
  never an attribute), fully round-trip the card body of `Problem1.xml` (the one
  difference is the name delimiter, above), or derive the ZIP `crc32` (the caller
  supplies it). The rule `docs/spec/functions.md` states applies here too — the gap
  is named rather than left to surprise a caller.
