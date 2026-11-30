using System;
using System.Collections;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace A2ui.WinUI.Interop
{
    /// <summary>
    /// The COM identity of a composed a2ui object (Renderer, Surface, SurfaceView, the flex panel,
    /// the template selector) when a2ui runs as IL. XAML composes these classes and, during a
    /// garbage collection, calls the outer's AddRef/Release; this identity's IUnknown and
    /// IReferenceTrackerTarget are the runtime's native ComWrappers code, so that is allowed. Other
    /// interfaces are answered by the Rust object (<see cref="ICustomQueryInterface"/>), and
    /// IInspectable's own methods forward to the Rust object's vtable. The Rust object is freed when
    /// this object is finalized. Created by the IL renderer (crates/a2ui-winui/src/dotnet_identity.rs).
    /// </summary>
    public sealed unsafe class RustComIdentity : ICustomQueryInterface
    {
        private readonly IntPtr identity;
        private readonly delegate* unmanaged[Stdcall]<IntPtr, Guid*, IntPtr*, int> qi;
        private readonly delegate* unmanaged[Stdcall]<IntPtr, void> destroy;

        /// <summary>Identities created and destroyed so far (for tests and diagnostics).</summary>
        public static int Created, Destroyed;

        private RustComIdentity(IntPtr identity, IntPtr qi, IntPtr destroy)
        {
            this.identity = identity;
            this.qi = (delegate* unmanaged[Stdcall]<IntPtr, Guid*, IntPtr*, int>)qi;
            this.destroy = (delegate* unmanaged[Stdcall]<IntPtr, void>)destroy;
        }

        ~RustComIdentity()
        {
            System.Threading.Interlocked.Increment(ref Destroyed);
            destroy(identity);
        }

        /// <summary>The IUnknown of a new identity for the Rust object at <paramref name="identity"/>, with one reference.</summary>
        public static IntPtr Create(IntPtr identity, IntPtr qi, IntPtr destroy)
        {
            System.Threading.Interlocked.Increment(ref Created);
            var managed = new RustComIdentity(identity, qi, destroy);
            return Wrappers.Instance.GetOrCreateComInterfaceForObject(managed, CreateComInterfaceFlags.TrackerSupport);
        }

        CustomQueryInterfaceResult ICustomQueryInterface.GetInterface(ref Guid iid, out IntPtr ppv)
        {
            IntPtr result = IntPtr.Zero;
            int hr;
            fixed (Guid* id = &iid)
            {
                hr = qi(identity, id, &result);
            }
            ppv = result;
            // NotHandled lets the wrapper's own table answer (IInspectable, IReferenceTrackerTarget).
            return hr >= 0 ? CustomQueryInterfaceResult.Handled : CustomQueryInterfaceResult.NotHandled;
        }

        // The Rust object's IInspectable vtable: [QueryInterface, AddRef, Release, GetIids, GetRuntimeClassName, GetTrustLevel].
        private IntPtr Slot(int index) => (*(IntPtr**)identity)[index];

        private static RustComIdentity Of(IntPtr dispatch) =>
            ComWrappers.ComInterfaceDispatch.GetInstance<RustComIdentity>((ComWrappers.ComInterfaceDispatch*)dispatch);

        [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvStdcall) })]
        private static int GetIids(IntPtr self, uint* count, Guid** iids)
        {
            var target = Of(self);
            return ((delegate* unmanaged[Stdcall]<IntPtr, uint*, Guid**, int>)target.Slot(3))(target.identity, count, iids);
        }

        [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvStdcall) })]
        private static int GetRuntimeClassName(IntPtr self, IntPtr* name)
        {
            var target = Of(self);
            return ((delegate* unmanaged[Stdcall]<IntPtr, IntPtr*, int>)target.Slot(4))(target.identity, name);
        }

        [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvStdcall) })]
        private static int GetTrustLevel(IntPtr self, int* level)
        {
            var target = Of(self);
            return ((delegate* unmanaged[Stdcall]<IntPtr, int*, int>)target.Slot(5))(target.identity, level);
        }

        private sealed class Wrappers : ComWrappers
        {
            public static readonly Wrappers Instance = new();
            private static readonly ComInterfaceEntry* Entries = CreateEntries();

            private static ComInterfaceEntry* CreateEntries()
            {
                GetIUnknownImpl(out var queryInterface, out var addRef, out var release);
                var vtable = (IntPtr*)RuntimeHelpers.AllocateTypeAssociatedMemory(typeof(RustComIdentity), IntPtr.Size * 6);
                vtable[0] = queryInterface;
                vtable[1] = addRef;
                vtable[2] = release;
                vtable[3] = (IntPtr)(delegate* unmanaged[Stdcall]<IntPtr, uint*, Guid**, int>)&GetIids;
                vtable[4] = (IntPtr)(delegate* unmanaged[Stdcall]<IntPtr, IntPtr*, int>)&GetRuntimeClassName;
                vtable[5] = (IntPtr)(delegate* unmanaged[Stdcall]<IntPtr, int*, int>)&GetTrustLevel;
                var entries = (ComInterfaceEntry*)RuntimeHelpers.AllocateTypeAssociatedMemory(typeof(RustComIdentity), sizeof(ComInterfaceEntry));
                entries[0].IID = new Guid("AF86E2E0-B12D-4C6A-9C5A-D7AA65101E90"); // IInspectable
                entries[0].Vtable = (IntPtr)vtable;
                return entries;
            }

            protected override ComInterfaceEntry* ComputeVtables(object obj, CreateComInterfaceFlags flags, out int count)
            {
                count = 1;
                return Entries;
            }

            protected override object CreateObject(IntPtr externalComObject, CreateObjectFlags flags) => throw new NotSupportedException();

            protected override void ReleaseObjects(IEnumerable objects) => throw new NotSupportedException();
        }
    }
}
