#include "pch.h"
#include "App.xaml.h"
#include "MainWindow.xaml.h"

#include <fstream>

using namespace winrt;
using namespace Microsoft::UI::Xaml;

namespace
{
    // XamlApp.log beside the executable: errors that would otherwise only end the process.
    void log(hstring const& text)
    {
        wchar_t path[MAX_PATH];
        GetModuleFileNameW(nullptr, path, MAX_PATH);
        std::wstring file(path);
        file.replace(file.size() - 3, 3, L"log");
        std::ofstream(file, std::ios::app) << to_string(text) << "\n";
    }
}

namespace winrt::XamlApp::implementation
{
    App::App()
    {
#ifdef A2UI_WINUI_STATIC
        // The library is linked in: route its classes' activation to it.
        a2ui_winui::use_static_library();
#endif
        UnhandledException([](IInspectable const&, UnhandledExceptionEventArgs const& e) {
            log(L"unhandled: " + e.Message());
        });
    }

    void App::OnLaunched(LaunchActivatedEventArgs const&)
    {
        try {
            m_window = make<MainWindow>();
            m_window.Activate();
        } catch (hresult_error const& e) {
            log(L"OnLaunched: " + e.message());
            throw;
        }
    }
}
