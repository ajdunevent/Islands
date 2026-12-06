use std::fmt::Write;
use std::path::Path;

fn main() {
    let root = Path::new("data");
    let mut files: Vec<String> = std::fs::read_dir(root.join("icons/scalable/actions"))
        .unwrap()
        .flatten()
        .map(|e| format!("icons/scalable/actions/{}", e.file_name().to_string_lossy()))
        .filter(|f| f.ends_with(".svg"))
        .collect();
    files.sort();
    files.push("style.css".to_string());
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gresources>\n  <gresource prefix=\"/net/dunevent/Islands\">\n",
    );
    for f in &files {
        let attrs = if f.ends_with(".svg") {
            " preprocess=\"xml-stripblanks\""
        } else {
            ""
        };
        writeln!(xml, "    <file{attrs}>{f}</file>").unwrap();
    }
    xml.push_str(
        "    <file alias=\"icons/scalable/apps/net.dunevent.Islands.svg\">icons/hicolor/scalable/apps/net.dunevent.Islands.svg</file>\n",
    );
    xml.push_str("  </gresource>\n</gresources>\n");
    let out = std::env::var("OUT_DIR").unwrap();
    let xml_path = Path::new(&out).join("islands.gresource.xml");
    std::fs::write(&xml_path, xml).unwrap();
    println!("cargo:rerun-if-changed=data");
    glib_build_tools::compile_resources(&["data"], xml_path.to_str().unwrap(), "islands.gresource");
}
