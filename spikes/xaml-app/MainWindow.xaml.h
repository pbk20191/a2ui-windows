#pragma once
#include "MainWindow.g.h"

namespace winrt::XamlApp::implementation
{
    struct MainWindow : MainWindowT<MainWindow>
    {
        MainWindow();

        // Wired in MainWindow.xaml (ClientMessage="OnClientMessage").
        void OnClientMessage(A2ui::WinUI::SurfaceView const& sender, A2ui::WinUI::ClientMessageEventArgs const& args);
    };
}

namespace winrt::XamlApp::factory_implementation
{
    struct MainWindow : MainWindowT<MainWindow, implementation::MainWindow>
    {
    };
}
