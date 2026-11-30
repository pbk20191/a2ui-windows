//! Build-script helper for executables that host a2ui-winui without an installed Windows App
//! Runtime:
//!
//! 1. writes a registration-free WinRT manifest (from the pinned `*.appxfragment` files in
//!    `metadata/WindowsAppSDK-2.7.0`) and embeds it into the executable;
//! 2. copies the runtime payload (`Microsoft.WindowsAppRuntime.2.msix`, extracted into
//!    `.deps/runtime-x64` by `tools/fetch-winappsdk.ps1`) next to the executable.
//!
//! Call `selfcontained::stage()` from `build.rs`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

const FRAGMENTS: [&str; 3] = ["foundation", "interactiveexperiences", "winui"];

/// Parts of the Windows App Runtime that WinUI 3 does not use (Windows AI and ML, search,
/// widgets, deployment agents) are not deployed: about 65 of its 120 MB. WebView2's
/// `Microsoft.Web.WebView2.Core.dll` is not part of the runtime at all (the WebView2 SDK ships
/// it), so its classes are left out of the manifest too. Prefixes of file names, any case.
const EXCLUDED: [&str; 17] = [
    "onnxruntime",
    "directml",
    "npudetect",
    "perceptivestreaming",
    "microsoft.windows.ai.",
    "microsoft.windows.search",
    "microsoft.asg.semanticindex",
    "microsoft.windows.widgets",
    "microsoft.windows.workloads",
    "microsoft.windows.management.deployment",
    "windowsappsdk.appxdeploymentextensions",
    "windowsappruntime.deploymentextensions",
    "deploymentagent.exe",
    "restartagent.exe",
    "pushnotificationslongrunningtask",
    "microsoft.web.webview2.core",
    "msix",
];

fn excluded(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.ends_with(".onnxe") || EXCLUDED.iter().any(|prefix| name.starts_with(prefix))
}

pub fn stage() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let metadata = root.join("metadata/WindowsAppSDK-2.7.0");
    let payload = std::env::var_os("A2UI_WINAPPSDK_RUNTIME")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(".deps/runtime-x64"));
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    // OUT_DIR = target/<profile>/build/<package>/out
    let exe_dir = out_dir.ancestors().nth(3).unwrap().to_path_buf();

    let manifest = out_dir.join("app.manifest");
    fs::write(&manifest, app_manifest(&metadata)).unwrap();
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());

    if !payload.join("Microsoft.UI.Xaml.dll").exists() {
        panic!(
            "Windows App Runtime payload not found at {}; run tools/fetch-winappsdk.ps1 first",
            payload.display()
        );
    }
    copy_payload(&payload, &exe_dir);
    // For hosts built outside Cargo (C++, C#, ...) that load a2ui_winui.dll by registration-free
    // activation: the same manifest plus the library's own classes.
    let runtime = activatable_classes(&metadata);
    let winui_dll = library_classes("a2ui_winui.dll", "A2ui.WinUI");
    fs::write(exe_dir.join("a2ui-host.manifest"), base_manifest(&format!("{runtime}{winui_dll}"))).unwrap();
    // Hosts that link the static library route A2ui.* to A2uiWinUIGetActivationFactory themselves.
    fs::write(exe_dir.join("a2ui-host-static.manifest"), base_manifest(&runtime)).unwrap();
    for name in FRAGMENTS {
        println!("cargo:rerun-if-changed={}", metadata.join(format!("{name}.appxfragment")).display());
    }
    println!("cargo:rerun-if-env-changed=A2UI_WINAPPSDK_RUNTIME");
}

/// Full application manifest: OS compatibility, PerMonitorV2 DPI, and the runtime's classes.
pub fn app_manifest(metadata: &Path) -> String {
    base_manifest(&activatable_classes(metadata))
}

/// Application manifest with OS compatibility (`maxversiontested`, which XAML islands require),
/// PerMonitorV2 DPI, and the given `asmv3:file` entries.
pub fn base_manifest(files: &str) -> String {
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

/// `asmv3:file` entries listing every in-process activatable class of the runtime. This is the
/// fragment a host adds to its own manifest.
pub fn activatable_classes(metadata: &Path) -> String {
    let mut files = String::new();
    for name in FRAGMENTS {
        let text = fs::read_to_string(metadata.join(format!("{name}.appxfragment"))).unwrap();
        let mut open = false;
        let mut skip = false;
        for line in text.lines().map(str::trim) {
            if let Some(path) = between(line, "<Path>", "</Path>") {
                if open {
                    files.push_str("  </asmv3:file>\n");
                }
                skip = excluded(path);
                open = !skip;
                if open {
                    writeln!(files, "  <asmv3:file name=\"{path}\">").unwrap();
                }
            } else if skip {
                continue;
            } else if let Some(class) = between(line, "ActivatableClassId=\"", "\"") {
                let threading = between(line, "ThreadingModel=\"", "\"").unwrap_or("both");
                writeln!(files, "    <winrtv1:activatableClass name=\"{class}\" threadingModel=\"{threading}\"/>").unwrap();
            } else if line.starts_with("</InProcessServer>") && open {
                files.push_str("  </asmv3:file>\n");
                open = false;
            }
        }
        if open {
            files.push_str("  </asmv3:file>\n");
        }
    }
    files
}

/// `asmv3:file` entry for a library DLL's activatable classes (`<namespace>.Renderer`, `.Host`).
pub fn library_classes(dll: &str, namespace: &str) -> String {
    let mut file = format!("  <asmv3:file name=\"{dll}\">\n");
    for class in ["Renderer", "Host", "SurfaceView", "XamlMetaDataProvider"] {
        writeln!(file, "    <winrtv1:activatableClass name=\"{namespace}.{class}\" threadingModel=\"both\"/>").unwrap();
    }
    file.push_str("  </asmv3:file>\n");
    file
}

fn between<'a>(line: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let begin = line.find(start)? + start.len();
    let len = line[begin..].find(end)?;
    Some(&line[begin..begin + len])
}

/// Copies the payload (minus MSIX package metadata), with an explicit stack.
fn copy_payload(from: &Path, to: &Path) {
    let mut stack = vec![(from.to_path_buf(), to.to_path_buf())];
    while let Some((src, dst)) = stack.pop() {
        fs::create_dir_all(&dst).unwrap();
        for entry in fs::read_dir(&src).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with("Appx") || name_str == "[Content_Types].xml" || excluded(&name_str) {
                continue;
            }
            let target = dst.join(&name);
            if entry.file_type().unwrap().is_dir() {
                stack.push((entry.path(), target));
            } else if !target.exists() {
                fs::copy(entry.path(), &target).unwrap();
            }
        }
    }
}
