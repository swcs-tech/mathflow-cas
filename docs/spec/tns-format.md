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

`Problem1.xml` round-trips too once the five non-XML elements are copied verbatim:
6489 stored bytes expand to 11800 and go back to the same 6489
(`tixc::expand`/`compress`, pinned by a test). The earlier reading — "the card body
is binary, so a text model of it invents names" — was right about the *symptom* and
wrong about the cause: those payloads are text, stored in a token layer this crate
did not decode. See the next section.

### The text-token layer — **solved** (2026-12-05)

A card payload is **text**, not a binary value. What a byte scan reads as binary is
the card's own compact text: two 4-bit shorthand tables and a UTF-8 escape.
`src/text.rs` is that layer in both directions.

| Stored byte | Meaning |
| --- | --- |
| `0x20`–`0x7E`, tab, LF, CR | the character itself |
| `0xA0 \| n` | first shorthand table, index `n` in the low nibble, then two indexes per byte |
| `0xF0 \| n` | second shorthand table, same packing, `0x0F` terminating |
| `0xB0`–`0xEF` | the second nibble of a packed pair |
| `0x80`, then two bytes | a three-byte UTF-8 character, lead bits stripped |
| `0x01`–`0x07`, then one byte | a two-byte UTF-8 character |
| `0x08`, then three bytes | a four-byte UTF-8 character |
| `0x0B`, then two bytes | the rarer three-byte form |

```
table 1  " etaionsrhAlcduFmfpgybwvkxqjz,.'"
table 2  "0123456789AN,.EFx; (){}[]^+-/*PB"      A/F/N/P/B are control nibbles
```

Solved by decoding `Problem1.xml` of the measured sample and checking the result
against the text the device printed — every row of that file:

| Stored payload | Decoded text |
| --- | --- |
| `a2 8e 1a` | `true` |
| `af 13 b7 1a` | `false` |
| `fa 32 ca 7a 71 c2 a8 a7 3c 4a 8a 8c 1a 4f` | `mRow(2,[[1,2][3,4]],1)` |
| `fa 7a 72 c4 af 3c 4a 8a 8f` | `[[2,4][3,4]]` |
| `80 22 12 33 2e` | `−3.` (the device's minus is U+2212) |
| `f8 a9 a3 a3 a3 1a 4a ca 33 ae a4 ff` | `8^(((1)/(3)))` |
| `fa 51 c9 c2 5a 6f` | `{1,9,25}` |

Two consequences, both measured:

- **The container's CRC and `uncompressed_size` are the fully decoded document's.**
  Decoding both entries of `session1.tns` gives exactly 1174 and 12339 bytes, with
  CRC32 `0x42E67477` and `0x390CE09C` — the numbers the local headers record. That
  closes the "unexplained CRC": nothing is left over once the text layer is decoded.
- **The text layer is not a card peculiarity.** `Document.xml`'s `<swver>` holds
  `f5 d4 d0 d2 59 a2 ff`, which decodes to `5.4.0.259 ` and is followed by the
  literal `SE CAS Win`.

The *reader* of a value is therefore not an expression parser at all: decode the
tokens and the device's printed text falls out. `src/tixc.rs`'s expander deliberately
keeps those five elements byte-exact (see *The encoder* above), which is what lets a
page be read and re-written without re-encoding it; `src/text.rs` is the layer above,
for a caller that wants the text.

### The page layout and its apps — **measured** (2026-12-06)

The page's shape is **not** in the `sp:auth` tree. It is the `card` element plus one
`<wdgt>` per pane, and both were measured by driving the software's own menus (Doc →
Page Layout → Select Layout) and saving each result:

| Save | `clay` | `h1` | `h2` | `w1` | `w2` | panes | arrangement |
| --- | --- | --- | --- | --- | --- | ---: | --- |
| one pane | `0` | 10000 | 10000 | 10000 | 10000 | 1 | one |
| two across (`panes2.tns`) | `1` | 10000 | 10000 | 5000 | 5000 | 2 | side by side |
| two down (`layout3.tns`) | `2` | 5000 | 5000 | 10000 | 10000 | 2 | stacked |
| one above two (`layout4.tns`) | `3` | 5000 | 5000 | 10000 | 5000 | 3 | full-width top |
| two above one (`layout5.tns`) | `4` | 5000 | 5000 | 5000 | 10000 | 3 | full-width bottom |
| `layout6.tns` | `5` | 5000 | 10000 | 5000 | 5000 | 3 | tall left |
| `layout7.tns` | `6` | 10000 | 5000 | 5000 | 5000 | 3 | tall right |
| 2×2 (`layout8.tns`) | `7` | 5000 | 5000 | 5000 | 5000 | 4 | 2×2 |

The four sizes are in ten-thousandths of the page, and the pane order is the order the
`<wdgt>` elements appear in. Each pane's app is its widget's `type`:

| App | Widget | State it carries |
| --- | --- | --- |
| Calculator | `TI.Scratchpad` | `sp:mFlags`, `sp:value`, the `sp:auth` tree, then the `sp:erow`s |
| — (empty pane) | `TI.Placeholder` | `<ph:mFlags>1040</ph:mFlags>` and nothing else |
| Graphs | `TI.GeoGrapher` | a whole `gg:*` object tree: axes, window, labels, objects |

So `sp:auth`, the tree this doc used to call "the widget tree", is the **Calculator
app's own format record** — a font table and a page element holding one text leaf. It
is identical for one, two, three and four panes, and the only thing a save changed
across the samples was `fst`/`cc` on one `formatEntry`: the format of the entry that
had the focus.

**What that closes:** a page of one to four panes is built from text —
`src/page.rs`'s [`LAYOUTS`](../../crates/study-calc-tns/src/page.rs) table, the
`TI.Placeholder` widget and the Calculator's own state. Our own pages were opened in
the software at 1, 2, 3 and 4 panes:
`fixtures/oracle/screens/writer-{two,three,four}-panes-opened.png`.

**What it does not close:** our app's three-pane layout is one row, and the device has
no three-across layout, so a three-pane document is written as `clay` 3 (one above two
below): same panes, different arrangement, named here rather than left to surprise.
The Graphs app is measured and written — see the next section.

### The Graphs app's widget — **solved for two curves** (2026-12-06)

The Graphs pane is a `TI.GeoGrapher` widget holding a serialised **scene**. Measured on
four saves: `graphs1.tns` (an empty graph), `graph-curve.tns` (`f1(x)=x^2`),
`graph-window.tns` (the same, panned) and `graph-two.tns` (`f1(x)=x^2` and
`f2(x)=sin(x)`).

| Part | What it says |
| --- | --- |
| `axes_system` | the window itself: `umin/umax/vmin/vmax`, plus camera and style |
| two `axis` objects | each samples `1.6×` its window edge (`sm1`/`sm2`) |
| `grid`, twelve `number`+`text` pairs | the grid and the axis-end labels, whose values are the window's edges |
| `expression` + `graph` + `label` | one plotted function: its text and colour, the plot, and the `f1(x)=…` caption |
| `gg:wdgt` tail | editor widgets, empty |

The parts a page has to change, and how each was found:

- **The window** is `axes_system`'s four numbers, and the panned save proves it: every
  other number that moved followed from them (`axis.sm1/sm2` at exactly `1.6×`, the four
  axis-end labels' numbers and printed text, and `aazm` 4 → 0, which is the device's
  "Zoom Standard" flag giving way to a custom window).
- **A plotted function is three objects**, and their cross-references are ids: the
  `graph`'s `par` is `1 <expression id>`, the `label`'s `par` is the `graph`'s id, and a
  fresh page's ids continue from the scene's last — `22 23 24` for `f1`, `25 26 27` for
  `f2`. Each curve also carries the device's own **colour** (`65791` blue for `f1`,
  `16646144` red for `f2`) and a caption placement measured per slot.
- **The whole scene is text too** — the same token layer as a row's value. `<gg:umin>`
  holds `80 22 12 31 30` (`−10`) and the tick labels are table-packed. **Writing it as
  raw UTF-8 makes the software refuse the whole document** ("An error was found in the
  format of this document") — the same failure a UTF-8 row produces, and the reason
  `graph.rs` encodes every text run while leaving the markup alone.

`page.rs` writes the pane from the measured scene with those values patched and the
function's objects appended; `Page::with_page` takes the app per pane, and
`GraphPane::new(window, curve)` the graph. Confirmed on the device: a page we wrote with
`f1(x)=x^2` in a `[−5, 5] × [−5, 5]` window opens showing exactly that, with its
caption — `fixtures/oracle/screens/writer-graph-pane-opened.png`.

**Both curves are written.** `graph-two.tns` gave `f2` its ids, colour and caption, and
`GraphPane { window, curves }` writes up to two trios. Confirmed on the device at two
curves: `fixtures/oracle/screens/writer-two-curves-opened.png`.

**What is not written:** a **third curve** — the device's colour and caption placement
are measured for two, and a third would need its own sample. And the caption's geometry
is the measured one rather than computed from the curve, so a caption can sit a little
off its curve and, in a narrow pane, clip (visible on `f2` in that screenshot).

**What is copied rather than computed:** the scene's other numbers (grid style, tick
text metrics, camera) and its `gg:guid`. They are the device's own; inventing them
would be guessing at a schema with two hundred fields.

### Authoring a row — **solved for every value** (2026-12-05)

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

The page's start is written from the measured pieces rather than copied from a file:
the `prob` head, the `card` layout (from the table above), the Calculator widget's
flags and its format tree, the rows, and one `TI.Placeholder` per empty pane. The head
is plain ASCII once decoded (`urn:TI.Problem`, `h1="10000"`), so nothing in it needs a
blob.

**And a page we wrote reads back.** `Page::read_rows` parses a saved page's
`sp:erow`s — payload decoded through the text layer, XML entities undone, `failed` from
the presence of `sp:full` (the device's own signal: its eight error rows are exactly
the eight without one). So opening a document shows the history it was saved with,
error rows and surds included.

**Every value a result can print is now carried**, because a value is text: a surd
(`√2` → `80 22 1a 32`), a boolean (`true`), a matrix (`[[2,4][3,4]]`), an approximate
float (`−3.`), `π`, a list. `page::write_text` escapes what XML owns and then runs
`text::encode`; the app no longer drops non-ASCII rows. What was measured before and
still holds: **raw UTF-8** in a row makes the software refuse the whole document, so a
glyph never goes in as UTF-8 — it goes in as the device's own token bytes (or, for a
character the tables have no literal for, a numeric reference).

**Confirmed on the device (2026-12-06).** `value-rows.tns` opens and shows all four
values — a surd (`√2`), a boolean (`true`), a typeset 2×2 matrix and an approximate
float (`−3.`); screenshot `fixtures/oracle/screens/device-value-rows.png`.
`appended.tns` — the sample's 48 rows read back from the file, plus `2+2 → 4` and an
error row written **without** `sp:full` — opens and shows every row, the error as
`"Error: Domain error"` (`device-appended-rows.png`). So both written shapes are
accepted, and the error row's missing `sp:full` is the device's own marker rather than
something it needs.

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

**What the number actually meant** (solved 2026-12-05, and not needed for writing):
it is the CRC32 and length of the fully **decoded** document. The stored form still
holds the card's text tokens — `<swver> 0xF5 0xD4 0xD0 0xD2 0x59 0xA2 0xFF SE CAS Win
` — and decoding them gives 1174 bytes for `Document.xml` and 12339 for
`Problem1.xml`, with CRCs `0x42E67477` and `0x390CE09C`: exactly the header's numbers.
See *The text-token layer* above.

### Still open

**A third curve, and a caption's geometry.** Two curves are written; a third would need
its own measured colour and caption slot, and every caption uses the measured placement
rather than one computed from its curve. Everything else in P5 is measured or named
above.

**Confirmed on the device, still to do:** an authored row whose value is a surd or a
boolean has been written and decoded in tests, but not yet opened in the software.
One differential save — one document, one such row — is the experiment.

## What the crate does and does not do

- **Does**: `read` → version, entry names, methods, sizes, CRCs and payload byte
  ranges, with typed errors; `decrypt_header` → the key header and its seed;
  `decrypt_body` → the still-compressed plaintext, byte-identical to the device;
  `encrypt_header`/`encrypt_body`/`encrypt_payload` → the same in reverse;
  `tixc::expand` → ordinary XML plus a report of what could not be resolved;
  `tixc::compress` → the abbreviated form again, byte-identical on `Document.xml` and
  on `Problem1.xml`; `text::decode`/`text::encode` → the card's text-token layer, so a
  row can carry a surd, a boolean, a matrix or an approximate float;
  `page::Page::with_rows`/`with_panes` → a page written with those rows at one to four
  panes; `page::Page::read_rows` → a saved page's rows back, error rows and surds
  included, plus a count that says whether any row did not read; `write` → a container
  that is byte-identical to the device's; `write_document` → the whole pipeline from
  XML text.
- **Does not**: escape attribute names (`0x0F` is not modelled — a name is escaped,
  never an attribute), write a third plotted function, compute the graph scene's layout
  metrics or caption placements (they are copied from the measured widget), reproduce the
  device's
  *table-packed* text encoding byte for byte (`text::encode` writes literal and UTF-8
  forms, which the device's decoder accepts), find a payload's end by tracking the
  token state (it scans for the closing escape, so a payload whose continuation bytes
  spell that pair would end early), or derive the ZIP `crc32` (the caller supplies it,
  though what it covers is now known). The rule `docs/spec/functions.md` states applies here too — the gap
  is named rather than left to surprise a caller.
