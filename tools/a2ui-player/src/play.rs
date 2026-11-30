// Included by main.rs; `backend`, `bindings`, `api` and `NAMESPACE` come from the including
// module.

use std::cell::RefCell;

use windows_core::{AgileReference, Interface, Result, HSTRING};
use api::{ComponentRequestedEventArgs, IHostStatics, Renderer, Surface};
use bindings::Microsoft::UI::Xaml::Controls::{StackPanel, TextBlock};
use bindings::Windows::Win32::*;

thread_local! {
    static WINDOWS: RefCell<Vec<(isize, Surface)>> = const { RefCell::new(Vec::new()) };
}

pub fn play(catalogs: Vec<String>, messages: Vec<String>, delay: u64, strict: bool) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED as u32).ok()? };
    let factory = backend::activation_factory(&format!("{NAMESPACE}.Renderer")).expect("renderer factory");
    let renderer: Renderer = unsafe { factory.ActivateInstance() }?.cast()?;
    let host: IHostStatics = backend::activation_factory(&format!("{NAMESPACE}.Host")).expect("host factory").cast()?;
    register_class();
    renderer.SetStrict(strict)?;
    for catalog in &catalogs {
        if let Err(e) = renderer.AddCatalog(&HSTRING::from(catalog.as_str())) {
            eprintln!("catalog refused: {}", e.message());
        }
    }

    // Keep the revokers: dropping one unregisters its handler.
    let _created = renderer.SurfaceCreated(|_, surface| {
        if let Err(e) = surface.ok().and_then(show_surface) {
            eprintln!("cannot show surface: {}", e.message());
        }
    })?;
    let _deleted = renderer.SurfaceDeleted(|_, surface| {
        let Ok(id) = surface.ok().and_then(|s| s.SurfaceId()) else { return };
        let hwnd = WINDOWS.with(|w| w.borrow().iter().find(|(_, s)| s.SurfaceId().ok() == Some(id.clone())).map(|(h, _)| *h));
        if let Some(hwnd) = hwnd {
            unsafe { _ = DestroyWindow(HWND(hwnd as *mut _)) };
        }
    })?;
    let _messages = renderer.ClientMessage(|_, args| {
        let Ok(args) = args.ok() else { return };
        if let Ok(json) = args.Json() {
            println!("{}", json.to_string_lossy());
        }
        // What a transport would attach as metadata (surfaces created with sendDataModel).
        if let Ok(model) = args.RendererDataModel()
            && !model.is_empty()
        {
            eprintln!("a2uiRendererDataModel: {}", model.to_string_lossy());
        }
    })?;

    let _components = renderer.ComponentRequested(|_, args| {
        if let Err(e) = args.ok().and_then(draw_component) {
            eprintln!("cannot draw component: {}", e.message());
        }
    })?;

    if delay == 0 {
        for message in &messages {
            if let Err(e) = renderer.ProcessMessage(&HSTRING::from(message.as_str())) {
                eprintln!("rejected: {}", e.message());
            }
        }
    } else {
        let agile = AgileReference::new(&renderer)?;
        std::thread::spawn(move || {
            let renderer = agile.resolve().expect("resolve renderer");
            for message in messages {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                if let Err(e) = renderer.ProcessMessage(&HSTRING::from(message.as_str())) {
                    eprintln!("rejected: {}", e.message());
                }
            }
        });
    }

    let use_pretranslate = std::env::var_os("A2UI_NO_PRETRANSLATE").is_none();
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if use_pretranslate && pretranslate(&host, &msg) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    renderer.Close()?;
    Ok(())
}

/// Draws a custom catalog's component as its type and properties, with the elements of the
/// children it names below.
fn draw_component(args: &ComponentRequestedEventArgs) -> Result<()> {
    // A child element has one parent: release the children of the element drawn last time.
    if let Ok(old) = args.Element().and_then(|e| e.cast::<StackPanel>()) {
        old.Children()?.Clear()?;
    }
    let panel = StackPanel::new()?;
    let text = TextBlock::new()?;
    let properties = args.Properties()?.to_string_lossy();
    text.SetText(&HSTRING::from(format!("{} {properties}", args.Component()?.to_string_lossy())))?;
    panel.Children()?.Append(&text)?;
    let properties: serde_json::Value = serde_json::from_str(&properties).unwrap_or_default();
    let mut ids: Vec<&str> = Vec::new();
    for value in properties.as_object().into_iter().flat_map(|p| p.values()) {
        match value {
            serde_json::Value::String(id) => ids.push(id),
            serde_json::Value::Array(items) => ids.extend(items.iter().filter_map(serde_json::Value::as_str)),
            _ => {}
        }
    }
    for id in ids {
        if let Ok(child) = args.GetChild(&HSTRING::from(id)) {
            panel.Children()?.Append(&child)?;
        }
    }
    args.SetElement(&panel)
}

/// `Host.PreTranslateMessage` through the statics interface from our own factory (the
/// projected static method would look the class up in the registry).
fn pretranslate(host: &IHostStatics, msg: &MSG) -> bool {
    let mut handled = false;
    let hr = unsafe { (Interface::vtable(host).PreTranslateMessage)(host.as_raw(), msg as *const MSG as u64, &mut handled) };
    hr.is_ok() && handled
}

fn show_surface(surface: &Surface) -> Result<()> {
    let hwnd = create_window(&surface.SurfaceId()?.to_string_lossy());
    surface.AttachToWindow(hwnd.0 as u64)?;
    WINDOWS.with(|w| w.borrow_mut().push((hwnd.0 as isize, surface.clone())));
    Ok(())
}

const CLASS: windows_core::PCWSTR = windows_core::w!("A2uiPlayerSurface");

fn register_class() {
    unsafe {
        let instance = GetModuleHandleW(windows_core::PCWSTR::null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: HINSTANCE(instance.0),
            hCursor: LoadCursorW(None, IDC_ARROW),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }
}

fn create_window(title: &str) -> HWND {
    unsafe {
        let instance = GetModuleHandleW(windows_core::PCWSTR::null());
        let title = HSTRING::from(format!("A2UI — {title}"));
        let hwnd = CreateWindowExW(
            0,
            CLASS,
            &title,
            (WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN) as u32,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            520,
            720,
            None,
            None,
            Some(HINSTANCE(instance.0)),
            None,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        hwnd
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg as i32 {
        WM_SIZE => {
            let surface = WINDOWS.with(|w| w.borrow().iter().find(|(h, _)| *h == hwnd.0 as isize).map(|(_, s)| s.clone()));
            if let Some(surface) = surface {
                let mut rect = RECT::default();
                unsafe { _ = GetClientRect(hwnd, &mut rect) };
                let _ = surface.SetBounds(0, 0, rect.right - rect.left, rect.bottom - rect.top);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let empty = WINDOWS.with(|w| {
                let mut w = w.borrow_mut();
                if let Some(i) = w.iter().position(|(h, _)| *h == hwnd.0 as isize) {
                    let (_, surface) = w.remove(i);
                    let _ = surface.Detach();
                }
                w.is_empty()
            });
            if empty {
                unsafe { PostQuitMessage(0) };
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
