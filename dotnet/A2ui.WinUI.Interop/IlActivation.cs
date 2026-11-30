using System;
using System.Runtime.InteropServices;

namespace A2ui.WinUI.Interop
{
    /// <summary>
    /// Routes CsWinRT's activation of <c>A2ui.WinUI.*</c> classes to a2ui compiled to IL, instead of
    /// the native A2ui.WinUI.dll. Call <see cref="Install"/> once, before the first renderer.
    /// </summary>
    public static class IlActivation
    {
        /// <summary>How many activation factories the IL renderer has handed out.</summary>
        public static int Activations;

        public static void Install()
        {
            WinRT.ActivationFactory.ActivationHandler = (name, iid) =>
            {
                if (!name.StartsWith("A2ui.WinUI.", StringComparison.Ordinal)) return IntPtr.Zero;
                IntPtr factory;
                unsafe
                {
                    fixed (char* chars = name)
                    {
                        factory = MainModule.a2ui_il_activation_factory((ushort*)chars, (nuint)name.Length);
                    }
                }
                if (factory == IntPtr.Zero) return IntPtr.Zero;
                System.Threading.Interlocked.Increment(ref Activations);
                Marshal.QueryInterface(factory, in iid, out IntPtr result);
                Marshal.Release(factory);
                return result;
            };
        }
    }
}
