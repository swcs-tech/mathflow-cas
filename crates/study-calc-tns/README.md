# study-calc-tns

Reads and writes the container a TI-Nspire document is stored in: the `*TIMLP0601`
header, a ZIP with the catalogue's `method 13` marking an encrypted entry, and the
XOR keystream a document's XML is scrambled with.

Nothing here talks to a device and nothing here needs TI software; the format was
measured against a document saved by the real Student Software and is written down
in `docs/spec/tns-format.md`.
