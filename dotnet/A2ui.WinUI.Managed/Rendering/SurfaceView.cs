using System.Runtime.InteropServices;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace A2ui.WinUI;

/// <summary>
/// XAML control that shows one surface of a renderer:
/// <c>&lt;a2ui:SurfaceView Renderer="{StaticResource Agent}" SurfaceId="main"/&gt;</c>. Empty until the
/// renderer has the surface, and again after the surface is deleted. Its <see cref="ClientMessage"/>
/// event repeats the renderer's messages about its surface.
/// </summary>
public sealed partial class SurfaceView : ContentControl
{
    const int RPC_E_WRONG_THREAD = unchecked((int)0x8001010E);

    public static DependencyProperty RendererProperty { get; } =
        DependencyProperty.Register(nameof(Renderer), typeof(Renderer), typeof(SurfaceView), new PropertyMetadata(null, (d, _) => ((SurfaceView)d).Refresh()));

    public static DependencyProperty SurfaceIdProperty { get; } =
        DependencyProperty.Register(nameof(SurfaceId), typeof(string), typeof(SurfaceView), new PropertyMetadata("", (d, _) => ((SurfaceView)d).Refresh()));

    Renderer? subscribed;
    // The renderer's handlers hold the view weakly: a renderer kept alive must not keep views alive.
    TypedEventHandler<Renderer, Surface>? created, deleted;
    TypedEventHandler<Renderer, ClientMessageEventArgs>? client;

    public SurfaceView()
    {
        ThreadPreparation.EnsureThread();
        // Surfaces lay out to the available width, like the rest of a page.
        HorizontalContentAlignment = HorizontalAlignment.Stretch;
    }

    public Renderer? Renderer
    {
        get => (Renderer?)GetValue(RendererProperty);
        set => SetValue(RendererProperty, value);
    }

    public string SurfaceId
    {
        get => (string)GetValue(SurfaceIdProperty);
        set => SetValue(SurfaceIdProperty, value);
    }

    /// <summary>The renderer's <c>ClientMessage</c> events that concern this view's surface.</summary>
    public event TypedEventHandler<SurfaceView, ClientMessageEventArgs>? ClientMessage;

    void Show(UIElement? content)
    {
        if (!ReferenceEquals(Content, content))
            Content = content;
    }

    void Refresh()
    {
        var renderer = Renderer;
        if (renderer is not null && !(renderer.Here && renderer.IsOpen))
            throw new COMException("the renderer is closed or belongs to another thread than this SurfaceView", RPC_E_WRONG_THREAD);
        if (!ReferenceEquals(subscribed, renderer))
        {
            if (subscribed is not null)
            {
                subscribed.SurfaceCreated -= created;
                subscribed.SurfaceDeleted -= deleted;
                subscribed.ClientMessage -= client;
            }
            subscribed = renderer;
            if (renderer is not null)
            {
                // Once the view is collected, the first event that finds it gone removes all three.
                var self = new WeakReference<SurfaceView>(this);
                TypedEventHandler<Renderer, Surface>? c = null, d = null;
                TypedEventHandler<Renderer, ClientMessageEventArgs>? m = null;
                void Unsubscribe(Renderer r)
                {
                    r.SurfaceCreated -= c;
                    r.SurfaceDeleted -= d;
                    r.ClientMessage -= m;
                }
                c = (r, s) => { if (self.TryGetTarget(out var v)) v.OnCreated(r, s); else Unsubscribe(r); };
                d = (r, s) => { if (self.TryGetTarget(out var v)) v.OnDeleted(r, s); else Unsubscribe(r); };
                m = (r, a) => { if (self.TryGetTarget(out var v)) v.OnClientMessage(r, a); else Unsubscribe(r); };
                (created, deleted, client) = (c, d, m);
                renderer.SurfaceCreated += created;
                renderer.SurfaceDeleted += deleted;
                renderer.ClientMessage += client;
            }
        }
        UIElement? content = null;
        var id = SurfaceId;
        if (renderer is not null && !string.IsNullOrEmpty(id))
        {
            try { content = renderer.GetSurface(id).Content; }
            catch (ArgumentException) { }
            catch (ObjectDisposedException) { }
        }
        Show(content);
    }

    void OnCreated(Renderer sender, Surface surface)
    {
        if (surface.SurfaceId == SurfaceId)
            Show(surface.Content);
    }

    void OnDeleted(Renderer sender, Surface surface)
    {
        if (surface.SurfaceId == SurfaceId)
            Show(null);
    }

    void OnClientMessage(Renderer sender, ClientMessageEventArgs args)
    {
        if (args.SurfaceId.Length > 0 && args.SurfaceId == SurfaceId)
            ClientMessage?.Invoke(this, args);
    }
}
