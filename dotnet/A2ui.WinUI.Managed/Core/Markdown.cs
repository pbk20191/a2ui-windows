using System.Text;

namespace A2ui.WinUI.Core;

public enum MdBlockKind { Paragraph, Heading, Bullet, Numbered, Quote, Code }

/// <summary>A run of text with its inline formatting.</summary>
public sealed class MdSpan
{
    public string Text { get; set; } = "";
    public bool Bold { get; set; }
    public bool Italic { get; set; }
    public bool Strike { get; set; }
    public bool Code { get; set; }
    internal bool Plain => !(Bold || Italic || Strike || Code);
    internal MdSpan Copy() => (MdSpan)MemberwiseClone();
}

/// <summary>A block; <see cref="Level"/> is the heading level or the list number.</summary>
public sealed record MdBlock(MdBlockKind Kind, int Level, List<MdSpan> Spans);

/// <summary>The basic catalog's simple Markdown (port of <c>markdown.rs</c>).</summary>
public static class Markdown
{
    /// <summary>True when the text renders as one run of unformatted text (possibly a heading).</summary>
    public static bool IsPlain(IReadOnlyList<MdBlock> blocks) => blocks.Count switch
    {
        0 => true,
        1 => blocks[0].Kind is MdBlockKind.Paragraph or MdBlockKind.Heading && blocks[0].Spans.All(s => s.Plain),
        _ => false,
    };

    public static string TextOf(MdBlock block) => string.Concat(block.Spans.Select(s => s.Text));

    public static List<MdBlock> Parse(string text)
    {
        var blocks = new List<MdBlock>();
        (MdBlockKind Kind, int Level, StringBuilder Raw)? open = null;
        List<string>? code = null;

        void Flush()
        {
            if (open is { } o)
            {
                blocks.Add(new MdBlock(o.Kind, o.Level, Inlines(o.Raw.ToString().Trim())));
                open = null;
            }
        }

        foreach (var line in Lines(text))
        {
            var trimmed = line.TrimStart();
            if (code is not null)
            {
                if (trimmed.StartsWith("```", StringComparison.Ordinal))
                {
                    blocks.Add(new MdBlock(MdBlockKind.Code, 0, code.Select(t => new MdSpan { Text = t, Code = true }).ToList()));
                    code = null;
                }
                else
                {
                    code.Add(line);
                }
                continue;
            }
            if (trimmed.StartsWith("```", StringComparison.Ordinal))
            {
                Flush();
                code = [];
                continue;
            }
            if (trimmed.Length == 0)
            {
                Flush();
                continue;
            }
            if (BlockStart(trimmed) is { } start)
            {
                Flush();
                if (start.Kind == MdBlockKind.Heading)
                    blocks.Add(new MdBlock(start.Kind, start.Level, Inlines(start.Body.Trim())));
                else
                    open = (start.Kind, start.Level, new StringBuilder(start.Body));
                continue;
            }
            if (open is { } current)
                current.Raw.Append(' ').Append(trimmed);
            else
                open = (MdBlockKind.Paragraph, 0, new StringBuilder(trimmed));
        }
        if (code is not null)
            blocks.Add(new MdBlock(MdBlockKind.Code, 0, code.Select(t => new MdSpan { Text = t, Code = true }).ToList()));
        Flush();
        return blocks;
    }

    /// <summary>Rust's <c>str::lines</c>: split at <c>\n</c>, drop a trailing <c>\r</c>, no final empty line.</summary>
    static IEnumerable<string> Lines(string text)
    {
        if (text.Length == 0)
            yield break;
        var parts = text.Split('\n');
        for (int i = 0; i < parts.Length; i++)
        {
            if (i == parts.Length - 1 && parts[i].Length == 0)
                yield break;
            var p = parts[i];
            yield return p.EndsWith('\r') ? p[..^1] : p;
        }
    }

    static (MdBlockKind Kind, int Level, string Body)? BlockStart(string line)
    {
        int hashes = 0;
        while (hashes < line.Length && line[hashes] == '#')
            hashes++;
        if (hashes is >= 1 and <= 6 && line.AsSpan(hashes).StartsWith(" "))
            return (MdBlockKind.Heading, hashes, line[(hashes + 1)..]);
        foreach (var marker in new[] { "- ", "* ", "+ " })
        {
            if (line.StartsWith(marker, StringComparison.Ordinal))
                return (MdBlockKind.Bullet, 0, line[2..]);
        }
        if (line.StartsWith("> ", StringComparison.Ordinal))
            return (MdBlockKind.Quote, 0, line[2..]);
        if (line == ">")
            return (MdBlockKind.Quote, 0, "");
        int digits = 0;
        while (digits < line.Length && line[digits] is >= '0' and <= '9')
            digits++;
        if (digits is >= 1 and <= 9)
        {
            var rest = line[digits..];
            if ((rest.StartsWith(". ", StringComparison.Ordinal) || rest.StartsWith(") ", StringComparison.Ordinal))
                && int.TryParse(line[..digits], out var n))
                return (MdBlockKind.Numbered, n, rest[2..]);
        }
        return null;
    }

    enum Mark { Bold, Italic, Strike }

    static bool Get(MdSpan s, Mark m) => m switch { Mark.Bold => s.Bold, Mark.Italic => s.Italic, _ => s.Strike };

    static void SetMark(MdSpan s, Mark m, bool v)
    {
        switch (m)
        {
            case Mark.Bold: s.Bold = v; break;
            case Mark.Italic: s.Italic = v; break;
            default: s.Strike = v; break;
        }
    }

    static bool IsAsciiPunctuation(int c) => c is >= 0x21 and <= 0x2F or >= 0x3A and <= 0x40 or >= 0x5B and <= 0x60 or >= 0x7B and <= 0x7E;

    static List<MdSpan> Inlines(string text)
    {
        // Work on code points, as the Rust code does on chars.
        var chars = text.EnumerateRunes().Select(r => r.Value).ToArray();
        var spans = new List<MdSpan>();
        var style = new MdSpan();
        var buffer = new StringBuilder();
        int i = 0;

        void Flush()
        {
            if (buffer.Length > 0)
            {
                var s = style.Copy();
                s.Text = buffer.ToString();
                spans.Add(s);
                buffer.Clear();
            }
        }
        int? Find(int from, int[] marker)
        {
            for (int j = from; j < chars.Length - (marker.Length - 1); j++)
            {
                bool ok = true;
                for (int k = 0; k < marker.Length; k++)
                {
                    if (chars[j + k] != marker[k]) { ok = false; break; }
                }
                if (ok)
                    return j;
            }
            return null;
        }
        void Push(int cp) => buffer.Append(char.ConvertFromUtf32(cp));
        static bool IsWhite(int cp) => Rune.IsWhiteSpace(new Rune(cp));
        static bool IsAlnum(int cp) => Rune.IsLetterOrDigit(new Rune(cp)) || Rune.GetUnicodeCategory(new Rune(cp)) is System.Globalization.UnicodeCategory.LetterNumber or System.Globalization.UnicodeCategory.OtherNumber;

        while (i < chars.Length)
        {
            int c = chars[i];
            int? next = i + 1 < chars.Length ? chars[i + 1] : null;
            if (c == '\\' && next is { } n0 && IsAsciiPunctuation(n0))
            {
                Push(n0);
                i += 2;
                continue;
            }
            if (c == '`' && Find(i + 1, ['`']) is { } end)
            {
                Flush();
                var s = style.Copy();
                s.Text = string.Concat(chars[(i + 1)..end].Select(char.ConvertFromUtf32));
                s.Code = true;
                spans.Add(s);
                i = end + 1;
                continue;
            }
            if (c == '[' && Find(i + 1, [']', '(']) is { } close && Find(close + 2, [')']) is { } linkEnd)
            {
                for (int k = i + 1; k < close; k++)
                    Push(chars[k]);
                i = linkEnd + 1;
                continue;
            }
            bool isDouble = next == c && c is '*' or '_' or '~';
            if (isDouble || c is '*' or '_')
            {
                var marker = isDouble ? new[] { chars[i], chars[i + 1] } : new[] { chars[i] };
                int? prev = i > 0 ? chars[i - 1] : null;
                int? after = i + marker.Length < chars.Length ? chars[i + marker.Length] : null;
                bool intraword = c == '_' && prev is { } p && IsAlnum(p) && after is { } a && IsAlnum(a);
                var mark = c == '~' ? Mark.Strike : isDouble ? Mark.Bold : Mark.Italic;
                if (!intraword)
                {
                    bool on = Get(style, mark);
                    bool opens = !on && after is { } a2 && !IsWhite(a2) && Find(i + marker.Length + 1, marker) is not null;
                    if (on || opens)
                    {
                        Flush();
                        SetMark(style, mark, !on);
                        i += marker.Length;
                        continue;
                    }
                }
            }
            Push(c);
            i++;
        }
        Flush();
        return spans;
    }
}
