#include "pch.h"
#include "MainWindow.xaml.h"
#if __has_include("MainWindow.g.cpp")
#include "MainWindow.g.cpp"
#endif

#include <fstream>
#include <sstream>

using namespace winrt;
using namespace Microsoft::UI::Xaml;
namespace Json = winrt::Windows::Data::Json;

namespace
{
    // Messages from each file named on the command line: {"messages": [...]} or a JSON array.
    std::vector<hstring> load_messages()
    {
        std::vector<hstring> messages;
        for (int i = 1; i < __argc; ++i) {
            std::ifstream file(__wargv[i], std::ios::binary);
            std::stringstream buffer;
            buffer << file.rdbuf();
            Json::JsonValue value{ nullptr };
            if (!Json::JsonValue::TryParse(to_hstring(buffer.str()), value)) continue;
            Json::JsonArray list = value.ValueType() == Json::JsonValueType::Array
                ? value.GetArray()
                : value.GetObject().GetNamedArray(L"messages");
            for (auto const& item : list) messages.push_back(item.Stringify());
        }
        return messages;
    }
}

namespace winrt::XamlApp::implementation
{
    MainWindow::MainWindow()
    {
        InitializeComponent();
        // The renderer the markup declared as a resource.
        auto renderer = Root().Resources().Lookup(box_value(L"Agent")).as<A2ui::WinUI::Renderer>();
        for (auto const& message : load_messages()) renderer.ProcessMessage(message);
    }

    void MainWindow::OnClientMessage(A2ui::WinUI::SurfaceView const& sender, A2ui::WinUI::ClientMessageEventArgs const& args)
    {
        Status().Text(L"[" + sender.SurfaceId() + L"] " + args.Json());
    }
}
