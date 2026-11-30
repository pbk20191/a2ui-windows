//! Embeds the application manifest (system XAML islands need `maxversiontested`, Windows 10 1903
//! or later; no Windows App Runtime classes) and writes the manifests for hosts built outside
//! Cargo next to the executable: `a2ui-uwp-host.manifest` (DLL hosts: plus a2ui_uwp.dll's
//! classes) and `a2ui-uwp-host-static.manifest` (static hosts).
use std::fs;
use std::path::PathBuf;

const CLASSES: [&str; 4] = ["Renderer", "Host", "SurfaceView", "XamlMetaDataProvider"];

fn manifest(files: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly manifestVersion="1.0" xmlns="urn:schemas-microsoft-com:asm.v1"
    xmlns:asmv3="urn:schemas-microsoft-com:asm.v3" xmlns:winrtv1="urn:schemas-microsoft-com:winrt.v1">
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
      <maxversiontested Id="10.0.26100.0"/>
    </application>
  </compatibility>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </asmv3:windowsSettings>
  </asmv3:application>
{files}</assembly>
"#
    )
}

fn main() {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    // OUT_DIR = target/<profile>/build/<package>/out
    let exe_dir = out_dir.ancestors().nth(3).unwrap().to_path_buf();

    let app = out_dir.join("app.manifest");
    fs::write(&app, manifest("")).unwrap();
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", app.display());

    let mut dll = String::from("  <asmv3:file name=\"a2ui_uwp.dll\">\n");
    for class in CLASSES {
        dll.push_str(&format!("    <winrtv1:activatableClass name=\"A2ui.Uwp.{class}\" threadingModel=\"both\"/>\n"));
    }
    dll.push_str("  </asmv3:file>\n");
    fs::write(exe_dir.join("a2ui-uwp-host.manifest"), manifest(&dll)).unwrap();
    fs::write(exe_dir.join("a2ui-uwp-host-static.manifest"), manifest("")).unwrap();
    println!("cargo:rerun-if-changed=build.rs");
}
