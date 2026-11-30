// Spike 2: a WinUI 3 application (C++/WinRT, no XAML compiler, no .NET) whose window is XAML
// markup that declares the renderer and one SurfaceView per surface:
//
//   <a2ui:Renderer x:Key="Agent"/>   (a resource)
//   <a2ui:SurfaceView Renderer="{StaticResource Agent}" SurfaceId="..."/>
//
// - The markup is parsed at run time (XamlReader.Load). The app's IXamlMetadataProvider forwards
//   to the library's A2ui.WinUI.XamlMetaDataProvider, which is what a XAML compiler's generated
//   provider does for referenced component libraries.
// - The app owns Application and the DispatcherQueue; the renderer must not create its own.
// - A2ui.WinUI.Renderer is activated through the registration-free manifest
//   (target\debug\a2ui-host.manifest, embedded at link time), not an activation handler.
//
// Built with `build.cmd static`, the library is linked statically instead (A2UI_STATIC).
//
// Usage: winui-host.exe <messages.json> [Light|Dark]
//   messages: {"messages": [...]}, a JSON array, or JSON Lines
//   theme: RequestedTheme of the surface views (default: the app's theme)
#include <unknwn.h>
#undef GetCurrentTime  // windows.h macro clashes with Storyboard.GetCurrentTime
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Data.Json.h>
#include <winrt/Windows.UI.Xaml.Interop.h>
#include <winrt/Microsoft.UI.Xaml.h>
#include <winrt/Microsoft.UI.Xaml.Controls.h>
#include <winrt/Microsoft.UI.Xaml.Markup.h>
#include <winrt/Microsoft.UI.Xaml.XamlTypeInfo.h>
#include <winrt/A2ui.WinUI.h>
#include <roapi.h>
#include <winstring.h>
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

using namespace winrt;
using namespace winrt::Microsoft::UI::Xaml;
namespace A2 = winrt::A2ui::WinUI;
namespace Json = winrt::Windows::Data::Json;

static std::vector<hstring> load_messages(wchar_t const* path)
{
    std::ifstream file(path, std::ios::binary);
    std::stringstream buffer;
    buffer << file.rdbuf();
    hstring text = to_hstring(buffer.str());
    std::vector<hstring> messages;
    Json::JsonValue value{ nullptr };
    if (Json::JsonValue::TryParse(text, value)) {
        Json::JsonArray list = value.ValueType() == Json::JsonValueType::Array
            ? value.GetArray()
            : value.GetObject().GetNamedArray(L"messages");
        for (auto const& item : list) messages.push_back(item.Stringify());
    } else {
        std::wstringstream lines{ std::wstring(text) };
        for (std::wstring line; std::getline(lines, line);)
            if (line.find_first_not_of(L" \t\r") != std::wstring::npos) messages.emplace_back(line);
    }
    return messages;
}

#ifdef A2UI_STATIC
// Static library: no DLL to name in the manifest, so A2ui.* class ids go to the library's own
// entry point and everything else to the system (reg-free manifest for the runtime classes).
extern "C" int32_t __stdcall A2uiWinUIGetActivationFactory(void* classId, void** factory);

static int32_t __stdcall activation_handler(void* classId, guid const& iid, void** factory) noexcept
{
    wchar_t const* name = WindowsGetStringRawBuffer(static_cast<HSTRING>(classId), nullptr);
    if (std::wcsncmp(name, L"A2ui.", 5) == 0) {
        com_ptr<::IUnknown> unknown;
        int32_t hr = A2uiWinUIGetActivationFactory(classId, unknown.put_void());
        if (hr < 0) return hr;
        return unknown->QueryInterface(reinterpret_cast<GUID const&>(iid), factory);
    }
    return RoGetActivationFactory(static_cast<HSTRING>(classId), reinterpret_cast<GUID const&>(iid), factory);
}
#endif

struct App : ApplicationT<App, Markup::IXamlMetadataProvider>
{
    App(std::vector<hstring> messages, std::wstring theme) : m_messages(std::move(messages)), m_theme(std::move(theme)) {}

    void OnLaunched(LaunchActivatedEventArgs const&)
    {
        Resources().MergedDictionaries().Append(Controls::XamlControlsResources());

        // One SurfaceView per surface the messages create. The caption binds to the first
        // view's SurfaceId dependency property.
        std::wstring xaml = LR"(<ScrollViewer
  xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
  xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
  xmlns:a2ui="using:A2ui.WinUI">
  <ScrollViewer.Resources>
    <a2ui:Renderer x:Key="Agent"/>
  </ScrollViewer.Resources>
  <StackPanel Padding="16" Spacing="16">
    <TextBlock Style="{StaticResource CaptionTextBlockStyle}">
      <Run Text="Declared in XAML markup. First surface:"/>
      <Run Text="{Binding SurfaceId, ElementName=view0}"/>
    </TextBlock>
)";
        int index = 0;
        for (auto const& message : m_messages) {
            Json::JsonObject object{ nullptr };
            if (!Json::JsonObject::TryParse(message, object) || !object.HasKey(L"createSurface")) continue;
            hstring id = object.GetNamedObject(L"createSurface").GetNamedString(L"surfaceId");
            std::wstring theme = m_theme.empty() ? L"" : L"RequestedTheme=\"" + m_theme + L"\" ";
            xaml += L"    <a2ui:SurfaceView " + theme + L"x:Name=\"view" + std::to_wstring(index++) +
                L"\" Renderer=\"{StaticResource Agent}\" SurfaceId=\"" + std::wstring(id) + L"\"/>\n";
        }
        xaml += L"  </StackPanel>\n</ScrollViewer>";

        auto root = Markup::XamlReader::Load(xaml).as<Controls::ScrollViewer>();
        m_renderer = root.Resources().Lookup(box_value(L"Agent")).as<A2::Renderer>();
        std::wprintf(L"markup loaded: %d surface view(s), SurfaceIdProperty %s\n", index,
            A2::SurfaceView::SurfaceIdProperty() ? L"registered" : L"missing");
        std::fflush(stdout);

        // A renderer created on another thread cannot drive a view on this one (renderer state
        // is per thread): setting it must fail, not leave the view silently empty.
        if (index > 0) {
            A2::Renderer foreign{ nullptr };
            std::thread([&] {
                init_apartment(apartment_type::single_threaded);
                foreign = A2::Renderer();
            }).join();
            auto view = root.FindName(L"view0").as<A2::SurfaceView>();
            try {
                view.Renderer(foreign);
                std::wprintf(L"renderer from another thread: accepted\n");
            } catch (hresult_error const& e) {
                std::wprintf(L"renderer from another thread: rejected (0x%08X)\n", static_cast<uint32_t>(e.code()));
            }
            std::fflush(stdout);
            view.Renderer(m_renderer);

            // The view's own event: the renderer's messages about this view's surface.
            view.ClientMessage([](A2::SurfaceView const& sender, A2::ClientMessageEventArgs const& args) {
                std::wprintf(L"SurfaceView %s: %s\n", sender.SurfaceId().c_str(), args.Json().c_str());
                std::fflush(stdout);
            });
        }

        m_window = Window();
        m_window.Title(L"A2UI in a WinUI 3 app (XAML markup)");
        m_window.Content(root);

        m_renderer.ClientMessage([](auto&&, A2::ClientMessageEventArgs const& args) {
            std::wprintf(L"Renderer: %s\n", args.Json().c_str());
            std::fflush(stdout);
        });
        for (auto const& message : m_messages) m_renderer.ProcessMessage(message);
        m_window.Activate();
    }

    // What a XAML compiler generates for an app: its own types (none here), then the providers
    // of the framework and of each referenced component library.
    Markup::IXamlType GetXamlType(winrt::Windows::UI::Xaml::Interop::TypeName const& type)
    {
        if (auto found = m_provider.GetXamlType(type)) return found;
        return m_a2ui.GetXamlType(type);
    }
    Markup::IXamlType GetXamlType(hstring const& fullName)
    {
        if (auto found = m_provider.GetXamlType(fullName)) return found;
        return m_a2ui.GetXamlType(fullName);
    }
    com_array<Markup::XmlnsDefinition> GetXmlnsDefinitions()
    {
        return m_provider.GetXmlnsDefinitions();
    }

private:
    std::vector<hstring> m_messages;
    std::wstring m_theme;
    XamlTypeInfo::XamlControlsXamlMetaDataProvider m_provider;
    A2::XamlMetaDataProvider m_a2ui;
    Window m_window{ nullptr };
    A2::Renderer m_renderer{ nullptr };
};

int wmain(int argc, wchar_t** argv)
{
    if (argc < 2) {
        std::fwprintf(stderr, L"usage: winui-host <messages.json> [Light|Dark]\n");
        return 2;
    }
#ifdef A2UI_STATIC
    winrt_activation_handler = activation_handler;
#endif
    init_apartment(apartment_type::single_threaded);
    auto messages = load_messages(argv[1]);
    std::wstring theme = argc > 2 ? argv[2] : L"";
    Application::Start([&](auto&&) { make<App>(std::move(messages), theme); });
    return 0;
}
