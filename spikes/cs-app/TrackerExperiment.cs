using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using A2ui.WinUI;
using Microsoft.UI.Xaml.Controls;

namespace CsApp
{
    // --tracker-experiment: can a renderer's element tree take part in XAML's reference tracking
    // if the renderer's XAML base owns the tree's root through a tracker handle and nothing native
    // holds the elements strongly? The cycle: renderer → (tracker handle) root → host control →
    // its Click handler → a "page" object → its renderer field → renderer. A native strong
    // reference (what the renderer's Rust state holds today) is emulated with Marshal.AddRef.
    internal static partial class TrackerExperiment
    {
        private sealed partial class Probe : Button { }

        private sealed class Page
        {
            public Renderer Renderer;
            // The control, weakly: the page must not keep it alive itself.
            public WeakReference ProbeRef;
            public int Clicked;

            // Clicks the control through its automation peer; 1 if its handler ran.
            public int Click()
            {
                if (ProbeRef.Target is not Probe probe) return 0;
                var before = Clicked;
                ((Microsoft.UI.Xaml.Automation.Provider.IInvokeProvider)new Microsoft.UI.Xaml.Automation.Peers.ButtonAutomationPeer(probe)).Invoke();
                return Clicked - before;
            }
        }

        private static readonly List<Page> Kept = new();

        private static readonly Guid IID_ITrackerOwner = new("eb24c20b-9816-4ac7-8cff-36f67a118f4e");

        public static async Task Run(Action<string> report)
        {
            var lines = new List<string>();
            foreach (var (name, tracked, native) in new[]
            {
                ("root in a tracker handle only", true, false),
                ("tracker handle + native strong reference", true, true),
                ("native strong reference only (today)", false, true),
                ("root in a tracker handle only, page kept by the app", true, false),
            })
            {
                var weak = new List<WeakReference>();
                var keep = name.EndsWith("by the app");
                for (var i = 0; i < 3; i++) Make(weak, tracked, native, keep);
                var rounds = 0;
                while (rounds < 20 && weak.Any(w => w.IsAlive))
                {
                    GC.Collect();
                    GC.WaitForPendingFinalizers();
                    await Task.Delay(200);
                    rounds++;
                }
                var clicks = keep ? Kept.Sum(p => p.Click()) : 0;
                lines.Add($"{name}: {weak.Count(w => !w.IsAlive)}/{weak.Count} collected ({rounds} rounds)" + (keep ? $", controls still respond: {clicks}/{Kept.Count}" : ""));
            }
            report(string.Join("; ", lines));
        }

        // Builds one cycle and keeps no reference to it, except `weak` (the control and the page).
        [MethodImpl(MethodImplOptions.NoInlining)]
        private static unsafe void Make(List<WeakReference> weak, bool tracked, bool native, bool keep)
        {
            var renderer = new Renderer();
            var page = new Page { Renderer = renderer };
            var probe = new Probe { Content = "probe" };
            probe.Click += (_, _) => { _ = page.Renderer.Capabilities; page.Clicked++; };
            var root = new Border { Child = probe };

            var rootPtr = WinRT.MarshalInspectable<object>.FromManaged(root);
            if (tracked)
            {
                var rendererPtr = WinRT.MarshalInspectable<object>.FromManaged(renderer);
                var iid = IID_ITrackerOwner;
                Marshal.ThrowExceptionForHR(Marshal.QueryInterface(rendererPtr, in iid, out var owner));
                var vtable = *(IntPtr**)owner;
                IntPtr handle;
                Marshal.ThrowExceptionForHR(((delegate* unmanaged[Stdcall]<IntPtr, IntPtr*, int>)vtable[3])(owner, &handle));
                Marshal.ThrowExceptionForHR(((delegate* unmanaged[Stdcall]<IntPtr, IntPtr, IntPtr, int>)vtable[5])(owner, handle, rootPtr));
                Marshal.Release(owner);
                Marshal.Release(rendererPtr);
            }
            if (!native)
            {
                // The reference FromManaged took; with `native`, it stays as the native holder.
                Marshal.Release(rootPtr);
            }
            if (keep)
            {
                // The app keeps the page, not the control: the control lives through the renderer.
                Kept.Add(page);
                page.ProbeRef = new WeakReference(probe);
                weak.Add(page.ProbeRef);
                return;
            }
            weak.Add(new WeakReference(probe));
            weak.Add(new WeakReference(page));
        }
    }
}
