using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.PortableExecutable;
using Xunit;

namespace A2ui.WinUI.Tests;

/// <summary>
/// The C# implementation exposes exactly the runtime classes of <c>A2ui.WinUI.winmd</c> (the Rust
/// implementation's metadata) with the same members, so an app switches packages without code
/// changes. Members are compared by kind, name and parameter count, as a C# caller sees them
/// (WinRT <c>Close</c> is <c>Dispose</c>).
/// </summary>
public class ApiParityTests
{
    static readonly string[] Accessors = ["get_", "put_", "add_", "remove_"];

    /// <summary>The runtime classes of the winmd and their members: "kind name/arity".</summary>
    static Dictionary<string, SortedSet<string>> FromWinmd()
    {
        using var stream = File.OpenRead(Fixtures.Path("crates", "a2ui-winui", "winmd", "A2ui.WinUI.winmd"));
        using var pe = new PEReader(stream);
        var md = pe.GetMetadataReader();
        var classes = new Dictionary<string, SortedSet<string>>();
        foreach (var handle in md.TypeDefinitions)
        {
            var type = md.GetTypeDefinition(handle);
            if (md.GetString(type.Namespace) != "A2ui.WinUI" || (type.Attributes & System.Reflection.TypeAttributes.Interface) != 0)
                continue;
            var members = new SortedSet<string>(StringComparer.Ordinal);
            foreach (var p in type.GetProperties())
                members.Add("property " + md.GetString(md.GetPropertyDefinition(p).Name));
            foreach (var e in type.GetEvents())
                members.Add("event " + md.GetString(md.GetEventDefinition(e).Name));
            foreach (var m in type.GetMethods())
            {
                var method = md.GetMethodDefinition(m);
                var name = md.GetString(method.Name);
                if (Accessors.Any(name.StartsWith) && (method.Attributes & System.Reflection.MethodAttributes.SpecialName) != 0)
                    continue;
                var arity = method.GetParameters().Select(md.GetParameter).Count(p => p.SequenceNumber > 0);
                name = name switch { ".ctor" => "constructor", "Close" => "method Dispose", _ => "method " + name };
                members.Add($"{name}/{arity}");
            }
            classes[md.GetString(type.Name)] = members;
        }
        return classes;
    }

    static SortedSet<string> FromAssembly(Type type)
    {
        const BindingFlags flags = BindingFlags.Public | BindingFlags.Instance | BindingFlags.Static | BindingFlags.DeclaredOnly;
        var members = new SortedSet<string>(StringComparer.Ordinal);
        foreach (var p in type.GetProperties(flags))
            members.Add("property " + p.Name);
        foreach (var e in type.GetEvents(flags))
            members.Add("event " + e.Name);
        foreach (var m in type.GetMethods(flags).Where(m => !m.IsSpecialName))
            members.Add($"method {m.Name}/{m.GetParameters().Length}");
        foreach (var c in type.GetConstructors(BindingFlags.Public | BindingFlags.Instance))
            members.Add($"constructor/{c.GetParameters().Length}");
        return members;
    }

    [Fact]
    public void Api_matches_winmd()
    {
        var expected = FromWinmd();
        Assert.True(expected.Count >= 7, $"winmd classes: {string.Join(", ", expected.Keys)}");
        Assert.True(expected.Values.Sum(m => m.Count) > 30, "winmd members not read");
        var assembly = typeof(Renderer).Assembly;
        var actual = assembly.GetExportedTypes().Where(t => t.Namespace == "A2ui.WinUI").ToDictionary(t => t.Name);
        Assert.Equal(expected.Keys.OrderBy(k => k, StringComparer.Ordinal), actual.Keys.OrderBy(k => k, StringComparer.Ordinal));
        foreach (var (name, members) in expected)
        {
            var mine = FromAssembly(actual[name]);
            // A WinRT static class has no constructor in C#; the projection adds none either.
            mine.RemoveWhere(m => m == "constructor/0" && !members.Contains(m));
            Assert.True(members.SetEquals(mine),
                $"{name}:\n  winmd only: {string.Join(", ", members.Except(mine))}\n  C# only: {string.Join(", ", mine.Except(members))}");
        }
    }
}
