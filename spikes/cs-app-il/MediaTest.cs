using System;
using System.Collections.Generic;
using System.IO;
using System.Net;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using A2ui.WinUI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace CsApp
{
    // --media: does an AudioPlayer that only the renderer's state holds stop playing when the
    // renderer is released by the collector (its state dropped on the finalizer thread)? The tone
    // is served from this process; playback is measured with this process's audio session meter.
    internal static class MediaTest
    {
        private const string Url = "http://localhost:8765/tone.wav";

        public static async Task Run(StackPanel page, Action<string> report)
        {
            using var server = Serve(Tone(20));

            // Control: the renderer is kept, its content leaves the tree: the player plays on.
            var kept = new Renderer();
            var host = new StackPanel();
            page.Children.Add(host);
            await Start(kept, host, "kept");
            var playing = await Peak();
            host.Children.Clear();
            await Collect();
            var offTree = await Peak();
            kept.Dispose();
            await Collect();
            var closed = await Peak();

            // The case: the renderer is dropped; the collector releases it on its thread.
            host = new StackPanel();
            page.Children.Add(host);
            await StartDropped(host);
            var playing2 = await Peak();
            host.Children.Clear();
            await Collect();
            var released = await Peak();

            report($"peak while playing: {playing:F3}; off the tree, renderer kept: {offTree:F3}; after Dispose: {closed:F3}; " +
                $"second player while playing: {playing2:F3}; after its renderer was collected: {released:F3}");
        }

        [MethodImpl(MethodImplOptions.NoInlining)]
        private static Task StartDropped(StackPanel host) => Start(new Renderer(), host, "dropped");

        private static async Task Start(Renderer renderer, StackPanel host, string id)
        {
            renderer.SurfaceCreated += (s, surface) => host.Children.Add(surface.Content);
            renderer.ProcessMessage("{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"" + id + "\",\"catalogId\":\"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json\"}}");
            renderer.ProcessMessage("{\"version\":\"1.0\",\"updateComponents\":{\"surfaceId\":\"" + id + "\",\"components\":[{\"id\":\"root\",\"component\":\"AudioPlayer\",\"url\":\"" + Url + "\"}]}}");
            await Task.Delay(1500);
            Play(host);
            // Until the tone is heard (the player opens the stream first).
            for (var i = 0; i < 40 && SessionPeak() == 0; i++) await Task.Delay(250);
            App.Trace("sessions: " + Sessions());
        }

        // Starts the player under `root`, keeping no reference to it.
        [MethodImpl(MethodImplOptions.NoInlining)]
        private static void Play(DependencyObject root)
        {
            var stack = new Stack<DependencyObject>();
            stack.Push(root);
            while (stack.Count > 0)
            {
                var item = stack.Pop();
                if (item is MediaPlayerElement element)
                {
                    var player = element.MediaPlayer;
                    player.Play();
                    App.Trace($"player: source {element.Source != null}, state {player.PlaybackSession.PlaybackState}, error handler set");
                    player.MediaFailed += (s, e) => App.Trace("media failed: " + e.Error + " " + e.ErrorMessage);
                    return;
                }
                for (var i = 0; i < VisualTreeHelper.GetChildrenCount(item); i++) stack.Push(VisualTreeHelper.GetChild(item, i));
            }
            throw new InvalidOperationException("no MediaPlayerElement");
        }

        private static async Task Collect()
        {
            for (var k = 0; k < 4; k++)
            {
                GC.Collect();
                GC.WaitForPendingFinalizers();
                await Task.Delay(250);
            }
            await Task.Delay(500);
        }

        // The highest peak of this process's audio sessions over a second.
        private static async Task<float> Peak()
        {
            float peak = 0;
            for (var i = 0; i < 20; i++)
            {
                peak = Math.Max(peak, SessionPeak());
                await Task.Delay(50);
            }
            return peak;
        }

        private static string Sessions()
        {
            var enumerator = (IMMDeviceEnumerator)new MMDeviceEnumerator();
            if (enumerator.GetDefaultAudioEndpoint(0, 1, out var device) != 0 || device == null) return "no default endpoint";
            var iid = typeof(IAudioSessionManager2).GUID;
            device.Activate(ref iid, 1, IntPtr.Zero, out var manager);
            ((IAudioSessionManager2)manager).GetSessionEnumerator(out var sessions);
            sessions.GetCount(out var count);
            var list = new List<string>();
            for (var i = 0; i < count; i++)
            {
                sessions.GetSession(i, out var control);
                ((IAudioSessionControl2)control).GetProcessId(out var id);
                ((IAudioMeterInformation)control).GetPeakValue(out var value);
                list.Add($"{id}:{value:F3}");
            }
            return $"me {Environment.ProcessId}; " + string.Join(", ", list);
        }

        private static float SessionPeak()
        {
            var enumerator = (IMMDeviceEnumerator)new MMDeviceEnumerator();
            enumerator.GetDefaultAudioEndpoint(0, 1, out var device);
            var iid = typeof(IAudioSessionManager2).GUID;
            device.Activate(ref iid, 1, IntPtr.Zero, out var manager);
            ((IAudioSessionManager2)manager).GetSessionEnumerator(out var sessions);
            sessions.GetCount(out var count);
            float peak = 0;
            var pid = (uint)Environment.ProcessId;
            for (var i = 0; i < count; i++)
            {
                sessions.GetSession(i, out var control);
                if (((IAudioSessionControl2)control).GetProcessId(out var id) >= 0 && id == pid)
                {
                    ((IAudioMeterInformation)control).GetPeakValue(out var value);
                    peak = Math.Max(peak, value);
                }
            }
            return peak;
        }

        // A sine tone (16-bit mono, 44.1 kHz) as a WAV file.
        private static byte[] Tone(int seconds)
        {
            const int rate = 44100;
            var samples = rate * seconds;
            using var stream = new MemoryStream();
            using var w = new BinaryWriter(stream);
            w.Write("RIFF"u8); w.Write(36 + samples * 2); w.Write("WAVE"u8);
            w.Write("fmt "u8); w.Write(16); w.Write((short)1); w.Write((short)1); w.Write(rate); w.Write(rate * 2); w.Write((short)2); w.Write((short)16);
            w.Write("data"u8); w.Write(samples * 2);
            for (var i = 0; i < samples; i++) w.Write((short)(Math.Sin(2 * Math.PI * 440 * i / rate) * 8000));
            w.Flush();
            return stream.ToArray();
        }

        private static HttpListener Serve(byte[] body)
        {
            var listener = new HttpListener();
            listener.Prefixes.Add("http://localhost:8765/");
            listener.Start();
            _ = Task.Run(async () =>
            {
                while (listener.IsListening)
                {
                    HttpListenerContext context;
                    try { context = await listener.GetContextAsync(); } catch { return; }
                    App.Trace("request: " + context.Request.HttpMethod + " " + context.Request.Url + " range " + context.Request.Headers["Range"]);
                    try
                    {
                        context.Response.ContentType = "audio/wav";
                        context.Response.ContentLength64 = body.Length;
                        await context.Response.OutputStream.WriteAsync(body);
                        context.Response.Close();
                    }
                    catch { }
                }
            });
            return listener;
        }

        [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
        private class MMDeviceEnumerator { }

        [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        private interface IMMDeviceEnumerator
        {
            int EnumAudioEndpoints(int dataFlow, int stateMask, out IntPtr devices);
            int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice device);
        }

        [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        private interface IMMDevice
        {
            int Activate(ref Guid iid, int context, IntPtr parameters, [MarshalAs(UnmanagedType.IUnknown)] out object result);
        }

        [ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        private interface IAudioSessionManager2
        {
            int GetAudioSessionControl(IntPtr session, int flags, out IntPtr control);
            int GetSimpleAudioVolume(IntPtr session, int flags, out IntPtr volume);
            int GetSessionEnumerator(out IAudioSessionEnumerator sessions);
        }

        [ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        private interface IAudioSessionEnumerator
        {
            int GetCount(out int count);
            int GetSession(int index, [MarshalAs(UnmanagedType.IUnknown)] out object session);
        }

        [ComImport, Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        private interface IAudioSessionControl2
        {
            int GetState(out int state);
            int GetDisplayName(out IntPtr name);
            int SetDisplayName(IntPtr name, IntPtr context);
            int GetIconPath(out IntPtr path);
            int SetIconPath(IntPtr path, IntPtr context);
            int GetGroupingParam(out Guid param);
            int SetGroupingParam(IntPtr param, IntPtr context);
            int RegisterAudioSessionNotification(IntPtr notifications);
            int UnregisterAudioSessionNotification(IntPtr notifications);
            int GetSessionIdentifier(out IntPtr id);
            int GetSessionInstanceIdentifier(out IntPtr id);
            [PreserveSig] int GetProcessId(out uint id);
        }

        [ComImport, Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        private interface IAudioMeterInformation
        {
            int GetPeakValue(out float peak);
        }
    }
}
