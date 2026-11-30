//! Regenerates the committed WinRT artifacts. Run from the workspace root:
//! `cargo run -p winui-bindgen`.
//!
//! 1. `metadata/stubs/Microsoft.Web.WebView2.Core.rdl` → its `.winmd` (for cppwinrt and midl)
//!    and `crates/a2ui-winui/idl/A2ui.WinUI.idl` → `crates/a2ui-winui/winmd/A2ui.WinUI.winmd`
//! 2. Windows App SDK + A2ui.WinUI metadata → `crates/winui-bindings/src/bindings.rs`
//!
//! The archived system XAML backend (`archive/system-xaml`) keeps its committed bindings; the
//! generator for them is in the `system-xaml-final` tag.
//!
//! The Windows App SDK metadata is the pinned copy in `metadata/` (see `metadata/README.md`).
//!
//! The public APIs are MIDL 3 files compiled by the Windows SDK's midl.exe (`midl.cmd`, which
//! needs Visual Studio's C++ tools): unlike windows-rdl, MIDL writes each runtime class's
//! members into the metadata, which XAML compilers read. Regenerating therefore needs Visual
//! Studio and the Windows SDK; building the crates does not (the `.winmd` files are committed).

const WINAPPSDK: &str = "metadata/WindowsAppSDK-2.7.0";
const API_IDL: &str = "crates/a2ui-winui/idl/A2ui.WinUI.idl";
const API_WINMD: &str = "crates/a2ui-winui/winmd/A2ui.WinUI.winmd";
/// Names-only stand-in for the WebView2 types Microsoft.UI.Xaml.winmd refers to (for cppwinrt).
const WEBVIEW2_STUB_RDL: &str = "metadata/stubs/Microsoft.Web.WebView2.Core.rdl";
const WEBVIEW2_STUB_WINMD: &str = "metadata/stubs/Microsoft.Web.WebView2.Core.winmd";

fn main() {
    let winappsdk = [
        "Microsoft.UI.Xaml.winmd",
        "Microsoft.UI.Text.winmd",
        "Microsoft.UI.winmd",
        "Microsoft.Foundation.winmd",
        "Microsoft.Graphics.winmd",
        "Microsoft.Windows.ApplicationModel.Resources.winmd",
    ]
    .map(|file| format!("{WINAPPSDK}/{file}"));

    windows_rdl::reader()
        .input(WEBVIEW2_STUB_RDL)
        .reference_default()
        .output(WEBVIEW2_STUB_WINMD)
        .write()
        .unwrap_or_else(|error| panic!("{error}"));

    let mut references: Vec<&str> = winappsdk.iter().map(String::as_str).collect();
    references.push(WEBVIEW2_STUB_WINMD);
    midl(API_IDL, API_WINMD, &references);

    windows_bindgen::builder()
        .input_default()
        .inputs(&winappsdk)
        .input(API_WINMD)
        .filter_file("tools/winui-bindgen/filter.txt")
        .implements([
            "Microsoft.UI.Xaml.IApplicationOverrides",
            "Microsoft.UI.Xaml.IElementFactory",
            "Microsoft.UI.Xaml.Controls.IDataTemplateSelectorOverrides",
            "Microsoft.UI.Xaml.IFrameworkElementOverrides",
            "Microsoft.UI.Xaml.Markup.IXamlMetadataProvider",
            "Microsoft.UI.Xaml.Markup.IXamlType",
            "Microsoft.UI.Xaml.Markup.IXamlMember",
            "A2ui.WinUI",
            "Windows.Foundation.IClosable",
            "Windows.Win32.IActivationFactory",
            "Windows.Win32.IReferenceTrackerExtension",
        ])
        .output("crates/winui-bindings/src/bindings.rs")
        .write();
}

/// Compiles a MIDL 3 file to `winmd` (Windows metadata is referenced by default).
fn midl(idl: &str, winmd: &str, references: &[&str]) {
    let status = std::process::Command::new("cmd")
        .args(["/c", r"tools\winui-bindgen\midl.cmd", idl, winmd])
        .args(references)
        .status()
        .expect("cmd");
    assert!(status.success(), "midl failed for {idl}");
}
