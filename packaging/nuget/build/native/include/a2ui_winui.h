// A2ui.WinUI for C++/WinRT apps that link the static library (MSBuild property
// A2uiWinUILinkage=static, which also defines A2UI_WINUI_STATIC).
//
// No DLL holds the library's classes then, so the app routes their activation to the linked
// library: call a2ui_winui::use_static_library() before the first A2ui.WinUI object is created
// (at the start of the App constructor, say). Other classes go to the activation handler
// installed before, or else to RoGetActivationFactory.
#pragma once

#include <unknwn.h>
#include <roapi.h>
#include <winstring.h>
#include <cwchar>
#include <winrt/base.h>

extern "C" int32_t __stdcall A2uiWinUIGetActivationFactory(void* classId, void** factory);

namespace a2ui_winui
{
    namespace detail
    {
        inline decltype(winrt_activation_handler) previous_handler = nullptr;

        inline int32_t __stdcall activation_handler(void* classId, winrt::guid const& iid, void** factory) noexcept
        {
            wchar_t const* name = WindowsGetStringRawBuffer(static_cast<HSTRING>(classId), nullptr);
            if (name && std::wcsncmp(name, L"A2ui.WinUI.", 11) == 0) {
                winrt::com_ptr<::IUnknown> unknown;
                int32_t hr = A2uiWinUIGetActivationFactory(classId, unknown.put_void());
                if (hr < 0) return hr;
                return unknown->QueryInterface(reinterpret_cast<GUID const&>(iid), factory);
            }
            if (previous_handler) return previous_handler(classId, iid, factory);
            return RoGetActivationFactory(static_cast<HSTRING>(classId), reinterpret_cast<GUID const&>(iid), factory);
        }
    }

    // Routes the activation of A2ui.WinUI classes to the linked library.
    inline void use_static_library() noexcept
    {
        if (winrt_activation_handler != detail::activation_handler) {
            detail::previous_handler = winrt_activation_handler;
            winrt_activation_handler = detail::activation_handler;
        }
    }
}
