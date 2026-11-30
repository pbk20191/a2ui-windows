// Spike: consume the renderer from a C++/WinRT console program without registration.
//
// Linking: the DLL is activated through the registration-free manifest; with A2UI_STATIC the
// static library is linked and an activation handler routes the library's classes to its entry
// point.
#include <unknwn.h>
#include <roapi.h>
#include <winstring.h>
#include <winrt/Windows.Foundation.h>
#include <cstdio>
#include <cwchar>

#include <winrt/A2ui.WinUI.h>
namespace a2ui = winrt::A2ui::WinUI;
#define A2UI_PREFIX L"A2ui.WinUI."
#define A2UI_ENTRY A2uiWinUIGetActivationFactory

#ifdef A2UI_STATIC
extern "C" int32_t __stdcall A2UI_ENTRY(void* classId, void** factory);

static int32_t __stdcall activation_handler(void* classId, winrt::guid const& iid, void** factory) noexcept
{
    wchar_t const* name = WindowsGetStringRawBuffer(static_cast<HSTRING>(classId), nullptr);
    if (std::wcsncmp(name, A2UI_PREFIX, std::wcslen(A2UI_PREFIX)) == 0) {
        winrt::com_ptr<::IUnknown> unknown;
        int32_t hr = A2UI_ENTRY(classId, unknown.put_void());
        if (hr < 0) return hr;
        return unknown->QueryInterface(reinterpret_cast<GUID const&>(iid), factory);
    }
    return RoGetActivationFactory(static_cast<HSTRING>(classId), reinterpret_cast<GUID const&>(iid), factory);
}
#endif

static int run();

int main()
{
    try {
        return run();
    } catch (winrt::hresult_error const& e) {
        std::wprintf(L"error 0x%08X: %s\n", static_cast<uint32_t>(e.code()), e.message().c_str());
        return 1;
    }
}

static int run()
{
    winrt::init_apartment(winrt::apartment_type::single_threaded);
#ifdef A2UI_STATIC
    winrt_activation_handler = activation_handler;
#endif

    a2ui::Renderer renderer;
    std::wprintf(L"capabilities: %s\n", renderer.Capabilities().c_str());

    int received = 0;
    auto token = renderer.ClientMessage([&](a2ui::Renderer const& sender, a2ui::ClientMessageEventArgs const& args) {
        ++received;
        std::wprintf(L"client message (sender ok: %d): %s\n", sender == renderer, args.Json().c_str());
    });
    renderer.ProcessMessage(LR"({"version":"1.0","deleteSurface":{"surfaceId":"s1"}})");
    renderer.ClientMessage(token);
    bool rejected = false;
    try {
        renderer.ProcessMessage(L"{}");  // not an A2UI message: rejected on the calling thread
    } catch (winrt::hresult_invalid_argument const&) {
        rejected = true;
    }
    std::wprintf(L"invalid message rejected: %d\n", rejected);
    renderer.Close();

    std::wprintf(L"received %d message(s)\n", received);
    return received == 1 && rejected ? 0 : 1;
}
