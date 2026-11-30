using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;

namespace A2ui.WinUI;

/// <summary>
/// XAML type information for this library's classes (port of <c>markup.rs</c>), so markup loaded at
/// run time (<c>XamlReader.Load</c>, Win32 hosts) can name <c>a2ui:SurfaceView</c> and
/// <c>a2ui:Renderer</c>. Framework types (the base class, String, Object) are stubs that carry only
/// their name; the parser resolves them itself.
/// </summary>
internal static partial class XamlTypes
{
    internal enum Kind { SurfaceView, Renderer, ContentControl, String, Object }

    /// <summary>The type information of one of this library's classes, or null.</summary>
    public static IXamlType? Find(string fullName) => fullName switch
    {
        "A2ui.WinUI.SurfaceView" => new XamlType(Kind.SurfaceView),
        "A2ui.WinUI.Renderer" => new XamlType(Kind.Renderer),
        _ => null,
    };

    static bool IsSystem(Kind kind) => kind is Kind.ContentControl or Kind.String or Kind.Object;

    sealed partial class XamlType(Kind kind) : IXamlType
    {
        T Flag<T>(T value) => IsSystem(kind) ? throw new NotImplementedException() : value;

        public IXamlType BaseType => kind switch
        {
            Kind.SurfaceView => new XamlType(Kind.ContentControl),
            Kind.Renderer => new XamlType(Kind.Object),
            _ => throw new NotImplementedException(),
        };

        public IXamlMember ContentProperty => Flag<IXamlMember>(null!);
        public string FullName => kind switch
        {
            Kind.SurfaceView => "A2ui.WinUI.SurfaceView",
            Kind.Renderer => "A2ui.WinUI.Renderer",
            Kind.ContentControl => "Microsoft.UI.Xaml.Controls.ContentControl",
            Kind.String => "String",
            _ => "Object",
        };
        public bool IsArray => Flag(false);
        public bool IsCollection => Flag(false);
        public bool IsConstructible => Flag(true);
        public bool IsDictionary => Flag(false);
        public bool IsMarkupExtension => Flag(false);
        public bool IsBindable => Flag(false);
        public IXamlType ItemType => Flag<IXamlType>(null!);
        public IXamlType KeyType => Flag<IXamlType>(null!);
        public IXamlType BoxedType => Flag<IXamlType>(null!);
        public Type UnderlyingType => kind switch
        {
            Kind.SurfaceView => typeof(SurfaceView),
            Kind.Renderer => typeof(Renderer),
            Kind.ContentControl => typeof(ContentControl),
            Kind.String => typeof(string),
            _ => typeof(object),
        };

        public object ActivateInstance() => kind switch
        {
            Kind.SurfaceView => new SurfaceView(),
            Kind.Renderer => new Renderer(),
            _ => throw new NotImplementedException(),
        };

        public object CreateFromString(string value) => throw new NotImplementedException();

        public IXamlMember GetMember(string name) => (kind, name) switch
        {
            (Kind.SurfaceView, "Renderer") => new XamlMember(true),
            (Kind.SurfaceView, "SurfaceId") => new XamlMember(false),
            _ when IsSystem(kind) => throw new NotImplementedException(),
            _ => null!,
        };

        public void AddToVector(object instance, object value) => throw new NotImplementedException();
        public void AddToMap(object instance, object key, object value) => throw new NotImplementedException();

        public void RunInitializer()
        {
            if (IsSystem(kind))
                throw new NotImplementedException();
        }
    }

    /// <summary><c>SurfaceView.Renderer</c> (<paramref name="renderer"/>) or <c>SurfaceView.SurfaceId</c>.</summary>
    sealed partial class XamlMember(bool renderer) : IXamlMember
    {
        public bool IsAttachable => false;
        public bool IsDependencyProperty => true;
        public bool IsReadOnly => false;
        public string Name => renderer ? "Renderer" : "SurfaceId";
        public IXamlType TargetType => new XamlType(Kind.SurfaceView);
        public IXamlType Type => new XamlType(renderer ? Kind.Renderer : Kind.String);

        public object GetValue(object instance)
        {
            var view = (SurfaceView)instance;
            return renderer ? view.Renderer! : view.SurfaceId;
        }

        public void SetValue(object instance, object value)
        {
            var view = (SurfaceView)instance;
            if (renderer)
                view.Renderer = (Renderer?)value;
            else
                view.SurfaceId = value as string ?? "";
        }
    }
}
