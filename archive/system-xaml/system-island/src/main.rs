//! Spike: the system XAML framework (`Windows.UI.Xaml`, part of Windows 10 1903+) in a plain
//! Win32 window, with no Windows App Runtime. Checks:
//!
//! - hosting through the COM interface `IDesktopWindowXamlSourceNative` (`AttachToWindow`);
//! - keyboard (Tab between text boxes) through `IDesktopWindowXamlSourceNative2::PreTranslateMessage`;
//! - a `Panel` subclass written in Rust (COM composition, measure/arrange overrides) that wraps
//!   toggle buttons, as the renderer's `FlexPanel` does on WinUI 3;
//! - `ContentDialog` with the island's `XamlRoot`;
//! - `DispatcherQueue.GetForCurrentThread` and `TryEnqueue` from a background thread.
//!
//! Usage: `spike-system-island [--no-pretranslate]`

#[allow(clippy::all)]
mod bindings;

use std::cell::RefCell;
use std::ffi::c_void;

use bindings::Windows::System::{DispatcherQueue, DispatcherQueueHandler};
use bindings::Windows::UI::Xaml::Controls::{Border, Button, ContentDialog, Panel, TextBlock, TextBox};
use bindings::Windows::UI::Xaml::Hosting::{DesktopWindowXamlSource, WindowsXamlManager};
use bindings::Windows::UI::Xaml::Markup::XamlReader;
use bindings::Windows::UI::Xaml::{FrameworkElement, IFrameworkElementOverrides, IFrameworkElementOverrides_Impl, UIElement};
use bindings::Windows::Foundation::{Rect, Size};
use bindings::Windows::Win32::*;
use windows_core::{implement, IUnknown_Vtbl, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR};

// ---------------------------------------------------------------------------------------------
// COM interop interfaces from windows.ui.xaml.hosting.desktopwindowxamlsource.h (not in metadata)

const IID_NATIVE: GUID = GUID::from_u128(0x3cbcf1bf_2f76_4e9c_96ab_e84b37972554);
const IID_NATIVE2: GUID = GUID::from_u128(0xe3dcd8c7_3057_4692_99c3_7b7720afda31);

#[repr(C)]
struct NativeVtbl {
    base: IUnknown_Vtbl,
    attach_to_window: unsafe extern "system" fn(*mut c_void, HWND) -> HRESULT,
    window_handle: unsafe extern "system" fn(*mut c_void, *mut HWND) -> HRESULT,
}

#[repr(C)]
struct Native2Vtbl {
    base: NativeVtbl,
    pre_translate_message: unsafe extern "system" fn(*mut c_void, *const MSG, *mut i32) -> HRESULT,
}

/// An owned interface pointer obtained by `QueryInterface` (released on drop).
struct Native(*mut c_void);

impl Native {
    fn query(source: &DesktopWindowXamlSource, iid: &GUID) -> Result<Self> {
        let mut ptr = std::ptr::null_mut();
        unsafe { source.query(iid, &mut ptr).ok()? };
        Ok(Self(ptr))
    }
    fn vtbl(&self) -> &Native2Vtbl {
        // Only the NativeVtbl part is used unless the pointer came from IID_NATIVE2.
        unsafe { &**(self.0 as *const *const Native2Vtbl) }
    }
    fn attach_to_window(&self, parent: HWND) -> Result<()> {
        unsafe { (self.vtbl().base.attach_to_window)(self.0, parent).ok() }
    }
    fn window_handle(&self) -> Result<HWND> {
        let mut hwnd = HWND::default();
        unsafe { (self.vtbl().base.window_handle)(self.0, &mut hwnd).ok()? };
        Ok(hwnd)
    }
    fn pre_translate_message(&self, msg: &MSG) -> bool {
        let mut handled = 0;
        unsafe { (self.vtbl().pre_translate_message)(self.0, msg, &mut handled).is_ok() && handled != 0 }
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        unsafe { (self.vtbl().base.base.Release)(self.0) };
    }
}

// ---------------------------------------------------------------------------------------------
// A Panel subclass: wraps children onto lines (what FlexPanel does for chips)

#[implement(IFrameworkElementOverrides)]
struct WrapPanel {
    spacing: f32,
}

impl WrapPanel_Impl {
    fn children(&self) -> Result<Vec<UIElement>> {
        let inner = self.base.as_option().as_ref().ok_or_else(|| windows_core::Error::from_hresult(HRESULT(0x80004003u32 as i32)))?;
        let children = inner.cast::<Panel>()?.Children()?;
        (0..children.Size()?).map(|i| children.GetAt(i)).collect()
    }
}

impl IFrameworkElementOverrides_Impl for WrapPanel_Impl {
    fn MeasureOverride(&self, available: &Size) -> Result<Size> {
        let (mut x, mut y, mut line, mut width) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for child in self.children()? {
            child.Measure(Size { Width: available.Width, Height: f32::INFINITY })?;
            let size = child.DesiredSize()?;
            if x > 0.0 && x + size.Width > available.Width {
                y += line + self.spacing;
                x = 0.0;
                line = 0.0;
            }
            x += size.Width + self.spacing;
            line = line.max(size.Height);
            width = width.max(x - self.spacing);
        }
        Ok(Size { Width: width, Height: y + line })
    }

    fn ArrangeOverride(&self, final_size: &Size) -> Result<Size> {
        let (mut x, mut y, mut line) = (0.0f32, 0.0f32, 0.0f32);
        for child in self.children()? {
            let size = child.DesiredSize()?;
            if x > 0.0 && x + size.Width > final_size.Width {
                y += line + self.spacing;
                x = 0.0;
                line = 0.0;
            }
            child.Arrange(Rect { X: x, Y: y, Width: size.Width, Height: size.Height })?;
            x += size.Width + self.spacing;
            line = line.max(size.Height);
        }
        Ok(*final_size)
    }

    fn OnApplyTemplate(&self) -> Result<()> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------

const NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;

thread_local! {
    static ISLAND: RefCell<Option<HWND>> = const { RefCell::new(None) };
    static TITLE: RefCell<Option<TextBlock>> = const { RefCell::new(None) };
    static REVOKERS: RefCell<Vec<windows_core::EventRevoker>> = const { RefCell::new(Vec::new()) };
}

fn load<T: Interface>(xaml: &str) -> Result<T> {
    XamlReader::Load(&HSTRING::from(xaml))?.cast()
}

fn build_content() -> Result<FrameworkElement> {
    let root: FrameworkElement = load(&format!(
        r#"<StackPanel {NS} Padding="24" Spacing="12" Background="{{ThemeResource ApplicationPageBackgroundThemeBrush}}">
  <TextBlock x:Name="Title" Text="System XAML island spike — 한글" FontSize="20"/>
  <TextBox x:Name="Name" Header="Name"/>
  <TextBox Header="Tab here"/>
  <Button x:Name="Show" Content="Show dialog"/>
  <Border x:Name="Chips" BorderThickness="1" BorderBrush="Gray" Padding="8"/>
</StackPanel>"#
    ))?;
    let find = |name: &str| root.FindName(&HSTRING::from(name));
    let title: TextBlock = find("Title")?.cast()?;
    let name: TextBox = find("Name")?.cast()?;
    let button: Button = find("Show")?.cast()?;
    let chips: Border = find("Chips")?.cast()?;

    // Rust Panel subclass with toggle buttons.
    let wrap = Panel::compose(WrapPanel { spacing: 6.0 })?;
    for i in 1..=9 {
        let chip: UIElement = load(&format!(r#"<ToggleButton {NS} Content="Option {i}"/>"#))?;
        wrap.Children()?.Append(&chip)?;
    }
    chips.SetChild(&wrap)?;

    let revoker = button.Click(move |sender, _| {
        let result = (|| -> Result<()> {
            let sender: UIElement = sender.ok()?.cast()?;
            let text = name.Text()?;
            println!("name = {}", text.to_string_lossy());
            let dialog: ContentDialog = load(&format!(
                r#"<ContentDialog {NS} Title="Hello" CloseButtonText="Close"><TextBlock Text="{}"/></ContentDialog>"#,
                text.to_string_lossy().replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;")
            ))?;
            dialog.SetXamlRoot(&sender.XamlRoot()?)?;
            let _ = dialog.ShowAsync()?;
            Ok(())
        })();
        if let Err(error) = result {
            println!("dialog failed: {error}");
        }
    })?;
    REVOKERS.with(|r| r.borrow_mut().push(revoker));
    TITLE.with(|t| *t.borrow_mut() = Some(title));
    Ok(root)
}

fn main() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED as u32).ok()? };
    let _manager = WindowsXamlManager::InitializeForCurrentThread()?;
    println!("system xaml initialized");

    let hwnd = create_window()?;
    let source = DesktopWindowXamlSource::new()?;
    let native = Native::query(&source, &IID_NATIVE)?;
    native.attach_to_window(hwnd)?;
    let island = native.window_handle()?;
    ISLAND.with(|i| *i.borrow_mut() = Some(island));
    resize(hwnd);
    source.SetContent(&build_content()?)?;
    println!("island shown");

    // A background thread posts back to the UI thread, as Renderer.ProcessMessage does.
    match DispatcherQueue::GetForCurrentThread() {
        Ok(queue) => {
            let queue = windows_core::AgileReference::new(&queue)?;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let queued = queue.resolve().and_then(|q| {
                    q.TryEnqueue(&DispatcherQueueHandler::new(|| {
                        TITLE.with(|t| {
                            if let Some(title) = t.borrow().as_ref() {
                                let _ = title.SetText(&HSTRING::from("System XAML island spike — updated from a worker thread"));
                            }
                        });
                        Ok(())
                    }))
                });
                println!("enqueued from worker: {queued:?}");
            });
        }
        Err(error) => println!("no DispatcherQueue on this thread: {error}"),
    }

    let native2 = Native::query(&source, &IID_NATIVE2)?;
    let pretranslate = !std::env::args().any(|a| a == "--no-pretranslate");
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if pretranslate && native2.pre_translate_message(&msg) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    drop(native2);
    drop(native);
    source.cast::<bindings::Windows::Foundation::IClosable>()?.Close()?;
    Ok(())
}

fn resize(parent: HWND) {
    let Some(island) = ISLAND.with(|i| *i.borrow()) else { return };
    let mut rect = RECT::default();
    unsafe {
        let _ = GetClientRect(parent, &mut rect);
        let _ = SetWindowPos(island, None, 0, 0, rect.right - rect.left, rect.bottom - rect.top, SWP_SHOWWINDOW as u32);
    }
}

fn create_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null());
        let class = windows_core::w!("A2uiSystemIslandSpike");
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
            windows_core::w!("A2UI system XAML island spike"),
            (WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN) as u32,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            560,
            520,
            None,
            None,
            Some(HINSTANCE(instance.0)),
            None,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        Ok(hwnd)
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        m if m == WM_SIZE as u32 => {
            resize(hwnd);
            LRESULT(0)
        }
        m if m == WM_DESTROY as u32 => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
