namespace A2ui.WinUI.Core;

/// <summary>String order by code point, which is the byte order of UTF-8 and so the order of Rust's
/// <c>String</c> (BTreeMap keys, <c>sort</c>). <see cref="StringComparer.Ordinal"/> orders UTF-16 code
/// units, which differs for strings that mix astral characters with U+E000..U+FFFF.</summary>
public sealed class CodePointOrder : IComparer<string>
{
    public static readonly CodePointOrder Instance = new();

    public int Compare(string? x, string? y)
    {
        if (ReferenceEquals(x, y))
            return 0;
        if (x is null)
            return -1;
        if (y is null)
            return 1;
        var a = x.EnumerateRunes();
        var b = y.EnumerateRunes();
        while (true)
        {
            var hasA = a.MoveNext();
            var hasB = b.MoveNext();
            if (!hasA || !hasB)
                return hasA ? 1 : hasB ? -1 : 0;
            var c = a.Current.Value.CompareTo(b.Current.Value);
            if (c != 0)
                return c;
        }
    }
}
