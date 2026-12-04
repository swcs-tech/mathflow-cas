//! Print the reference `Document.xml` and `Problem1.xml` expanded text, so the
//! authoring code can be written against what the software actually writes.
use study_calc_tns as tns;

fn main() {
    let bytes = std::fs::read("fixtures/oracle/tns/session1.tns").expect("sample");
    let parsed = tns::read(&bytes).expect("reads");
    for entry in &parsed.entries {
        let payload = entry.bytes(&bytes);
        let header = tns::decrypt_header(payload).expect("header");
        let plain = tns::decrypt_body(payload, &header).expect("body");
        let mut stored = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::DeflateDecoder::new(&plain[..]),
            &mut stored,
        )
        .expect("inflates");
        let (xml, _) = tns::expand_tixc(&stored);
        println!("===== {} =====", entry.name);
        println!("{}", String::from_utf8_lossy(&xml));
        println!();
    }
}
