//! Spike: host WinUI 3 content in a plain Win32 window (XAML island), self-contained.
//! Checks: Fluent styles, TextBox (IME), ContentDialog, Tab navigation via ContentPreTranslateMessage.

use std::cell::RefCell;

use windows_core::{implement, Array, IInspectable, Interface, Ref, Result, HRESULT, HSTRING, PCWSTR};
use winui_bindings::Microsoft::UI::Content::{ContentSizePolicy, DesktopChildSiteBridge};
use winui_bindings::Microsoft::UI::Dispatching::DispatcherQueueController;
use winui_bindings::Microsoft::UI::WindowId;
use winui_bindings::Microsoft::UI::Xaml::Controls::{
    Button, ContentDialog, StackPanel, TextBlock, TextBox, XamlControlsResources,
};
use winui_bindings::Microsoft::UI::Xaml::Hosting::{DesktopWindowXamlSource, WindowsXamlManager};
use winui_bindings::Microsoft::UI::Xaml::Markup::{
    IXamlMetadataProvider, IXamlMetadataProvider_Impl, IXamlType, XmlnsDefinition,
};
use winui_bindings::Microsoft::UI::Xaml::XamlTypeInfo::XamlControlsXamlMetaDataProvider;
use winui_bindings::Microsoft::UI::Xaml::{
    Application, IApplicationOverrides, IApplicationOverrides_Impl, LaunchActivatedEventArgs,
    Thickness,
};
use winui_bindings::Windows::Graphics::RectInt32;
use winui_bindings::Windows::UI::Xaml::Interop::TypeName;
use winui_bindings::Windows::Win32::*;

windows_link::link!("Microsoft.UI.Windowing.Core.dll" "system" fn ContentPreTranslateMessage(msg: *const MSG) -> bool);
windows_link::link!("Microsoft.Internal.FrameworkUdk.dll" "system" fn Windowing_GetWindowIdFromWindow(hwnd: HWND, id: *mut WindowId) -> HRESULT);

/// Minimal composed Application: supplies XAML type information for the built-in controls.
#[implement(IApplicationOverrides, IXamlMetadataProvider)]
struct App {
    provider: XamlControlsXamlMetaDataProvider,
}

impl IApplicationOverrides_Impl for App_Impl {
    fn OnLaunched(&self, _args: Ref<LaunchActivatedEventArgs>) -> Result<()> {
        Ok(())
    }
}

impl IXamlMetadataProvider_Impl for App_Impl {
    fn GetXamlType(&self, r#type: &TypeName) -> Result<IXamlType> {
        self.provider.GetXamlType(r#type)
    }
    fn GetXamlTypeByFullName(&self, full_name: &HSTRING) -> Result<IXamlType> {
        self.provider.GetXamlTypeByFullName(full_name)
    }
    fn GetXmlnsDefinitions(&self) -> Result<Array<XmlnsDefinition>> {
        self.provider.GetXmlnsDefinitions()
    }
}

/// Boxes a string as `IInspectable` (IReference<String>) for `Content`/`Header` properties.
fn boxed(text: &str) -> IInspectable {
    windows_reference::IReference::<HSTRING>::from(text).into()
}

thread_local! {
    static BRIDGE: RefCell<Option<DesktopChildSiteBridge>> = const { RefCell::new(None) };
    static NAME_BOX: RefCell<Option<TextBox>> = const { RefCell::new(None) };
    static REVOKERS: RefCell<Vec<windows_core::EventRevoker>> = const { RefCell::new(Vec::new()) };
}

fn show_dialog(sender: &Ref<IInspectable>) -> Result<()> {
    let sender: Button = sender.ok()?.cast()?;
    let text = NAME_BOX.with(|b| b.borrow().as_ref().map(TextBox::Text)).transpose()?.unwrap_or_default();
    println!("name = {}", text.to_string_lossy());
    let dialog = ContentDialog::new()?;
    dialog.SetXamlRoot(&sender.XamlRoot()?)?;
    dialog.SetTitle(&boxed("Hello"))?;
    dialog.SetContent(&boxed(&text.to_string_lossy()))?;
    dialog.SetCloseButtonText(&HSTRING::from("Close"))?;
    let _ = dialog.ShowAsync()?;
    Ok(())
}

fn main() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED as u32).ok()? };
    let _queue = DispatcherQueueController::CreateOnCurrentThread()?;
    let app = Application::compose(App { provider: XamlControlsXamlMetaDataProvider::new()? })?;
    let _xaml = WindowsXamlManager::InitializeForCurrentThread()?;
    app.Resources()?.MergedDictionaries()?.Append(&XamlControlsResources::new()?)?;
    println!("xaml initialized");

    if std::env::args().any(|a| a == "--window") {
        // Comparison mode: a WinUI 3 Window instead of an island.
        let window = winui_bindings::Microsoft::UI::Xaml::Window::new()?;
        window.SetContent(&build_content()?)?;
        window.Activate()?;
        println!("window shown");
        let mut msg = MSG::default();
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        return Ok(());
    }

    let hwnd = create_window()?;
    let mut id = WindowId::default();
    unsafe { Windowing_GetWindowIdFromWindow(hwnd, &mut id).ok()? };

    let source = DesktopWindowXamlSource::new()?;
    source.Initialize(id)?;
    let bridge = source.SiteBridge()?;
    bridge.SetResizePolicy(ContentSizePolicy::ResizeContentToParentWindow)?;
    source.SetContent(&build_content()?)?;
    resize(hwnd, &bridge)?;
    bridge.Show()?;
    BRIDGE.with(|b| *b.borrow_mut() = Some(bridge));
    println!("island shown");

    let pretranslate = !std::env::args().any(|a| a == "--no-pretranslate");
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if pretranslate && ContentPreTranslateMessage(&msg) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    drop(source);
    Ok(())
}

fn build_content() -> Result<StackPanel> {
    let panel = StackPanel::new()?;
    panel.SetSpacing(12.0)?;
    panel.SetBackground(&winui_bindings::Microsoft::UI::Xaml::Media::SolidColorBrush::CreateInstanceWithColor(
        winui_bindings::Windows::UI::Color { A: 255, R: 255, G: 200, B: 200 },
    )?)?;
    panel.SetMargin(Thickness { Left: 24.0, Top: 24.0, Right: 24.0, Bottom: 24.0 })?;

    let title = TextBlock::new()?;
    title.SetText(&HSTRING::from("A2UI island spike — 한글 입력 테스트"))?;

    let name = TextBox::new()?;
    name.SetHeader(&boxed("Name"))?;

    let other = TextBox::new()?;
    other.SetHeader(&boxed("Tab here"))?;

    let button = Button::new()?;
    button.SetContent(&boxed("Show dialog"))?;
    NAME_BOX.with(|b| *b.borrow_mut() = Some(name.clone()));
    let revoker = button.Click(|sender, _| {
        if let Err(error) = show_dialog(&sender) {
            println!("dialog failed: {error}");
        }
    })?;
    REVOKERS.with(|r| r.borrow_mut().push(revoker));

    let children = panel.Children()?;
    children.Append(&title)?;
    children.Append(&name)?;
    children.Append(&other)?;
    children.Append(&button)?;
    Ok(panel)
}

fn resize(hwnd: HWND, bridge: &DesktopChildSiteBridge) -> Result<()> {
    let mut rect = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rect).ok()? };
    bridge.MoveAndResize(RectInt32 {
        X: 0,
        Y: 0,
        Width: rect.right - rect.left,
        Height: rect.bottom - rect.top,
    })
}

fn create_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null());
        let class = windows_core::w!("A2uiIslandSpike");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: HINSTANCE(instance.0),
            hCursor: LoadCursorW(None, IDC_ARROW),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class,
            windows_core::w!("A2UI island spike"),
            (WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN) as u32,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            640,
            480,
            None,
            None,
            Some(HINSTANCE(instance.0)),
            None,
        );
        if hwnd.0.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        Ok(hwnd)
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg as i32 {
        WM_SIZE => {
            BRIDGE.with(|b| {
                if let Some(bridge) = b.borrow().as_ref() {
                    let _ = resize(hwnd, bridge);
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
