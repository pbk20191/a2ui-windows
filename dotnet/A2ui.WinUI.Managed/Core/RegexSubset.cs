using System.Globalization;
using System.Text;
using System.Text.RegularExpressions;

namespace A2ui.WinUI.Core;

/// <summary>A pattern the dialect refuses, with its protocol token.</summary>
public sealed class RegexRejectedException(string reason) : Exception(reason)
{
    public string Reason { get; } = reason;
}

/// <summary>Patterns already checked and compiled (or rejected); at most 256 are kept.</summary>
public sealed class RegexCache
{
    internal readonly Dictionary<string, (Regex? Regex, string? Rejection)> Entries = new();
}

/// <summary>
/// The A2UI regex dialect (port of <c>regex_subset.rs</c>): an ECMAScript-like subset in Unicode
/// mode, a static safety check, and translation to .NET <see cref="Regex"/> syntax. Matching is
/// on code points: sets containing astral code points become surrogate-pair alternations.
/// </summary>
public static class RegexSubset
{
    public const int MaxPattern = 256;
    public const int MaxValue = 4096;
    const int MaxBound = 65_535;
    const int MaxCodePoint = 0x10_FFFF;

    public const string PatternTooLong = "PATTERN_TOO_LONG";
    public const string UnsupportedSyntax = "UNSUPPORTED_SYNTAX";
    public const string NestedQuantifier = "NESTED_QUANTIFIER";
    public const string OverlappingAlternation = "OVERLAPPING_ALTERNATION";
    public const string AdjacentOverlap = "ADJACENT_OVERLAP";

    static readonly TimeSpan Timeout = TimeSpan.FromSeconds(1);

    /// <summary>Whether <paramref name="pattern"/> matches anywhere in <paramref name="value"/>.
    /// Throws <see cref="RegexRejectedException"/> for a refused pattern.</summary>
    public static bool Test(string pattern, string value, RegexCache? cache)
    {
        (Regex? Regex, string? Rejection) Compile()
        {
            try
            {
                var source = Translate(pattern);
                return (new Regex(source, RegexOptions.CultureInvariant, Timeout), null);
            }
            catch (RegexRejectedException e)
            {
                return (null, e.Reason);
            }
            catch (ArgumentException)
            {
                return (null, UnsupportedSyntax);
            }
        }
        (Regex? Regex, string? Rejection) entry;
        if (cache is null)
        {
            entry = Compile();
        }
        else if (!cache.Entries.TryGetValue(pattern, out entry))
        {
            if (cache.Entries.Count >= 256)
                cache.Entries.Clear();
            entry = Compile();
            cache.Entries[pattern] = entry;
        }
        if (entry.Rejection is { } reason)
            throw new RegexRejectedException(reason);
        if (value.EnumerateRunes().Count() > MaxValue)
            return false;
        try
        {
            return entry.Regex!.IsMatch(value);
        }
        catch (RegexMatchTimeoutException)
        {
            return false;
        }
    }

    /// <summary>Parses and checks <paramref name="pattern"/>, returning the equivalent .NET source.</summary>
    public static string Translate(string pattern)
    {
        if (pattern.EnumerateRunes().Count() > MaxPattern)
            throw new RegexRejectedException(PatternTooLong);
        Node tree;
        try
        {
            tree = new Parser(pattern).Parse();
        }
        catch (SyntaxError)
        {
            throw new RegexRejectedException(UnsupportedSyntax);
        }
        if (tree.Nested)
            throw new RegexRejectedException(NestedQuantifier);
        if (tree.Overlapping)
            throw new RegexRejectedException(OverlappingAlternation);
        if (tree.Adjacent)
            throw new RegexRejectedException(AdjacentOverlap);
        return tree.Out;
    }

    // ── code point sets ──────────────────────────────────────────────────────────

    static readonly List<(int, int)> Digit = [(0x30, 0x39)];
    static readonly List<(int, int)> Word = [(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)];
    static readonly List<(int, int)> Space =
    [
        (0x09, 0x0D), (0x20, 0x20), (0xA0, 0xA0), (0x1680, 0x1680), (0x2000, 0x200A), (0x2028, 0x2029),
        (0x202F, 0x202F), (0x205F, 0x205F), (0x3000, 0x3000), (0xFEFF, 0xFEFF),
    ];
    static readonly List<(int, int)> LineTerminators = [(0x0A, 0x0A), (0x0D, 0x0D), (0x2028, 0x2029)];

    static List<(int Start, int End)> Normalize(IEnumerable<(int Start, int End)> ranges)
    {
        var split = new List<(int Start, int End)>();
        foreach (var (start, end) in ranges)
        {
            if (start > end)
                continue;
            if (end < 0xD800 || start > 0xDFFF)
            {
                split.Add((start, end));
                continue;
            }
            if (start < 0xD800)
                split.Add((start, 0xD7FF));
            if (end > 0xDFFF)
                split.Add((0xE000, end));
        }
        split.Sort();
        var merged = new List<(int Start, int End)>();
        foreach (var (start, end) in split)
        {
            if (merged.Count > 0 && start <= merged[^1].End + 1)
                merged[^1] = (merged[^1].Start, Math.Max(merged[^1].End, end));
            else
                merged.Add((start, end));
        }
        return merged;
    }

    static List<(int Start, int End)> Complement(IEnumerable<(int Start, int End)> ranges)
    {
        var excluded = Normalize(ranges.Append((0xD800, 0xDFFF)));
        var result = new List<(int, int)>();
        int cursor = 0;
        foreach (var (start, end) in excluded)
        {
            if (start > cursor)
                result.Add((cursor, start - 1));
            cursor = end + 1;
        }
        if (cursor <= MaxCodePoint)
            result.Add((cursor, MaxCodePoint));
        return Normalize(result);
    }

    static List<(int Start, int End)> Union(IEnumerable<List<(int Start, int End)>> sets) => Normalize(sets.SelectMany(s => s));

    static bool Overlap(List<(int Start, int End)> a, List<(int Start, int End)> b)
    {
        int i = 0, j = 0;
        while (i < a.Count && j < b.Count)
        {
            if (a[i].End < b[j].Start)
                i++;
            else if (b[j].End < a[i].Start)
                j++;
            else
                return true;
        }
        return false;
    }

    // ── nodes ────────────────────────────────────────────────────────────────────

    sealed class Node
    {
        public string Out = "";
        public bool IsSet, IsGroup, IsAssertion, Nullable;
        public List<(int Start, int End)> First = new();
        public List<(int Start, int End)> Chars = new();
        public bool Unbounded;
        public List<List<(int Start, int End)>>? Alternation;
        public List<(int Start, int End)>? UnboundedRepeat;
        public bool Nested, Overlapping, Adjacent;

        public Node Copy() => (Node)MemberwiseClone();

        public static Node Empty() => new() { Nullable = true };

        public static Node Set(List<(int Start, int End)> ranges) =>
            new() { Out = SetSource(ranges), IsSet = true, First = ranges.ToList(), Chars = ranges };

        public static Node Anchor(string output) => new() { Out = output, IsAssertion = true, Nullable = true };

        public static Node Group(Node child, bool capturing)
        {
            var n = child.Copy();
            n.Out = (capturing ? "(" : "(?:") + child.Out + ")";
            n.IsSet = false;
            n.IsGroup = true;
            n.IsAssertion = false;
            return n;
        }

        public static Node Lookahead(Node child, bool negated) => new()
        {
            Out = (negated ? "(?!" : "(?=") + child.Out + ")",
            IsAssertion = true,
            Nullable = true,
            Unbounded = child.Unbounded,
            Nested = child.Nested,
            Overlapping = child.Overlapping,
            Adjacent = child.Adjacent,
        };

        public static Node Repeat(Node child, int min, int? max, bool lazy)
        {
            string quantifier = (min, max) switch
            {
                (0, null) => "*",
                (1, null) => "+",
                (0, 1) => "?",
                (_, null) => $"{{{min},}}",
                _ when min == max => $"{{{min}}}",
                _ => $"{{{min},{max}}}",
            };
            var body = child.IsSet || child.IsGroup ? child.Out : $"(?:{child.Out})";
            bool unboundedBody = max is null;
            bool multi = max is null || max > 1;
            bool overlappingAlternation = unboundedBody && child.Alternation is { } firsts
                && firsts.Select((a, i) => firsts.Skip(i + 1).Any(b => Overlap(a, b))).Any(x => x);
            bool consumed = max != 0;
            return new Node
            {
                Out = body + quantifier + (lazy ? "?" : ""),
                Nullable = min == 0 || child.Nullable,
                First = consumed ? child.First.ToList() : new(),
                Chars = consumed ? child.Chars.ToList() : new(),
                Unbounded = unboundedBody || child.Unbounded,
                UnboundedRepeat = unboundedBody ? child.Chars.ToList() : null,
                Nested = child.Nested || (multi && child.Unbounded),
                Overlapping = child.Overlapping || overlappingAlternation,
                Adjacent = child.Adjacent,
            };
        }

        public static Node Concat(List<Node> items)
        {
            if (items.Count == 0)
                return Empty();
            if (items.Count == 1)
                return items[0];
            var first = new List<(int, int)>();
            foreach (var item in items)
            {
                first.AddRange(item.First);
                if (!item.Nullable)
                    break;
            }
            bool adjacentHere = false;
            for (int i = 0; i < items.Count && !adjacentHere; i++)
            {
                if (items[i].UnboundedRepeat is not { } xChars)
                    continue;
                for (int j = i + 1; j < items.Count; j++)
                {
                    var y = items[j];
                    if (y.UnboundedRepeat is { } yChars && Overlap(xChars, yChars))
                    {
                        adjacentHere = true;
                        break;
                    }
                    if (!y.Nullable)
                        break;
                }
            }
            return new Node
            {
                Out = string.Concat(items.Select(i => i.Out)),
                Nullable = items.All(i => i.Nullable),
                First = Normalize(first),
                Chars = Union(items.Select(i => i.Chars)),
                Unbounded = items.Any(i => i.Unbounded),
                Nested = items.Any(i => i.Nested),
                Overlapping = items.Any(i => i.Overlapping),
                Adjacent = adjacentHere || items.Any(i => i.Adjacent),
            };
        }

        public static Node Alternate(List<Node> branches)
        {
            if (branches.Count == 1)
                return branches[0];
            return new Node
            {
                Out = string.Join("|", branches.Select(b => b.Out)),
                Nullable = branches.Any(b => b.Nullable),
                First = Union(branches.Select(b => b.First)),
                Chars = Union(branches.Select(b => b.Chars)),
                Unbounded = branches.Any(b => b.Unbounded),
                Alternation = branches.Select(b => b.First).ToList(),
                Nested = branches.Any(b => b.Nested),
                Overlapping = branches.Any(b => b.Overlapping),
                Adjacent = branches.Any(b => b.Adjacent),
            };
        }
    }

    /// <summary>.NET source matching one code point of <paramref name="ranges"/>: a class for the
    /// BMP part and surrogate pairs for the rest.</summary>
    static string SetSource(List<(int Start, int End)> ranges)
    {
        if (ranges.Count == 0)
            return "(?!)";
        var bmp = new StringBuilder();
        var astral = new List<string>();
        foreach (var (start, end) in ranges)
        {
            if (start <= 0xFFFF)
            {
                var e = Math.Min(end, 0xFFFF);
                bmp.Append(start == e ? U(start) : $"{U(start)}-{U(e)}");
            }
            if (end > 0xFFFF)
                astral.AddRange(SurrogateRanges(Math.Max(start, 0x10000), end));
        }
        var parts = new List<string>();
        if (bmp.Length > 0)
            parts.Add($"[{bmp}]");
        parts.AddRange(astral);
        return parts.Count == 1 && astral.Count == 0 ? parts[0] : "(?:" + string.Join("|", parts) + ")";
    }

    static string U(int cp) => "\\u" + cp.ToString("X4", CultureInfo.InvariantCulture);

    static IEnumerable<string> SurrogateRanges(int start, int end)
    {
        static (int Hi, int Lo) Pair(int cp)
        {
            var v = cp - 0x10000;
            return (0xD800 + (v >> 10), 0xDC00 + (v & 0x3FF));
        }
        var (hs, ls) = Pair(start);
        var (he, le) = Pair(end);
        if (hs == he)
        {
            yield return $"{U(hs)}[{U(ls)}-{U(le)}]";
            yield break;
        }
        yield return $"{U(hs)}[{U(ls)}-\\uDFFF]";
        if (he - hs > 1)
            yield return $"[{U(hs + 1)}-{U(he - 1)}][\\uDC00-\\uDFFF]";
        yield return $"{U(he)}[\\uDC00-{U(le)}]";
    }

    // ── parser ───────────────────────────────────────────────────────────────────

    sealed class SyntaxError : Exception;

    enum OpenerKind { Top, Group, Lookahead }

    sealed class Frame(OpenerKind kind, bool flag)
    {
        public readonly OpenerKind Kind = kind;
        /// <summary>Capturing (group) or negated (lookahead).</summary>
        public readonly bool Flag = flag;
        public readonly List<Node> Branches = new();
        public List<Node> Items = new();

        public Node Close()
        {
            Branches.Add(Node.Concat(Items));
            return Node.Alternate(Branches);
        }
    }

    abstract record Escape;
    sealed record CharEscape(int Cp) : Escape;
    sealed record SetEscape(List<(int Start, int End)> Ranges) : Escape;
    sealed record AnchorEscape(string Out) : Escape;

    const string WordClass = "[0-9A-Z_a-z]";

    sealed class Parser(string pattern)
    {
        readonly int[] cps = pattern.EnumerateRunes().Select(r => r.Value).ToArray();
        int pos;

        int? Peek(int offset) => pos + offset < cps.Length ? cps[pos + offset] : null;

        int Next()
        {
            var cp = Peek(0) ?? throw new SyntaxError();
            pos++;
            return cp;
        }

        bool Eat(int cp)
        {
            if (Peek(0) == cp)
            {
                pos++;
                return true;
            }
            return false;
        }

        public Node Parse()
        {
            var stack = new List<Frame> { new(OpenerKind.Top, false) };
            while (Peek(0) is { } cp)
            {
                switch (cp)
                {
                    case '|':
                    {
                        pos++;
                        var frame = stack[^1];
                        frame.Branches.Add(Node.Concat(frame.Items));
                        frame.Items = new();
                        break;
                    }
                    case '(':
                    {
                        pos++;
                        Frame opener;
                        if (Eat('?'))
                        {
                            opener = Next() switch
                            {
                                ':' => new Frame(OpenerKind.Group, false),
                                '=' => new Frame(OpenerKind.Lookahead, false),
                                '!' => new Frame(OpenerKind.Lookahead, true),
                                _ => throw new SyntaxError(),
                            };
                        }
                        else
                        {
                            opener = new Frame(OpenerKind.Group, true);
                        }
                        stack.Add(opener);
                        break;
                    }
                    case ')':
                    {
                        pos++;
                        if (stack.Count == 1)
                            throw new SyntaxError();
                        var frame = stack[^1];
                        stack.RemoveAt(stack.Count - 1);
                        var body = frame.Close();
                        var node = frame.Kind == OpenerKind.Group ? Node.Group(body, frame.Flag) : Node.Lookahead(body, frame.Flag);
                        PushTerm(stack[^1], node);
                        break;
                    }
                    default:
                        PushTerm(stack[^1], Atom());
                        break;
                }
            }
            if (stack.Count != 1)
                throw new SyntaxError();
            return stack[0].Close();
        }

        void PushTerm(Frame frame, Node atom)
        {
            if (Peek(0) is not { } q || !IsQuantifierStart(q))
            {
                frame.Items.Add(atom);
                return;
            }
            if (atom.IsAssertion)
                throw new SyntaxError();
            pos++;
            (int Min, int? Max) bounds = q switch
            {
                '*' => (0, null),
                '+' => (1, null),
                '?' => (0, 1),
                _ => BracedBounds(),
            };
            var lazy = Eat('?');
            if (Peek(0) is { } n && IsQuantifierStart(n))
                throw new SyntaxError();
            frame.Items.Add(Node.Repeat(atom, bounds.Min, bounds.Max, lazy));
        }

        (int, int?) BracedBounds()
        {
            var min = Decimal() ?? throw new SyntaxError();
            if (Eat('}'))
                return (min, min);
            if (!Eat(','))
                throw new SyntaxError();
            if (Eat('}'))
                return (min, null);
            var max = Decimal() ?? throw new SyntaxError();
            if (!Eat('}') || max < min)
                throw new SyntaxError();
            return (min, max);
        }

        int? Decimal()
        {
            var start = pos;
            long value = 0;
            while (Peek(0) is { } cp && cp is >= '0' and <= '9')
            {
                value = Math.Min(value * 10 + (cp - '0'), uint.MaxValue);
                pos++;
            }
            return pos > start && value <= MaxBound ? (int)value : null;
        }

        Node Atom()
        {
            var cp = Next();
            switch (cp)
            {
                case '^': return Node.Anchor("\\A");
                case '$': return Node.Anchor("\\z");
                case '.': return Node.Set(Complement(LineTerminators));
                case '[': return Node.Set(Class());
                case '\\':
                    return EscapeAt(false) switch
                    {
                        CharEscape c => Node.Set([(c.Cp, c.Cp)]),
                        SetEscape s => Node.Set(s.Ranges),
                        AnchorEscape a => Node.Anchor(a.Out),
                        _ => throw new SyntaxError(),
                    };
                case '{' or '}' or ']' or '*' or '+' or '?':
                    throw new SyntaxError();
                default:
                    return Node.Set(Normalize(new[] { (cp, cp) }));
            }
        }

        Escape EscapeAt(bool inClass)
        {
            var cp = Next();
            switch (cp)
            {
                case 'b' when inClass: return new CharEscape(0x08);
                case 'b': return new AnchorEscape(WordBoundary(false));
                case 'B' when inClass: throw new SyntaxError();
                case 'B': return new AnchorEscape(WordBoundary(true));
                case 'd': return new SetEscape(Digit.ToList());
                case 'D': return new SetEscape(Complement(Digit));
                case 'w': return new SetEscape(Word.ToList());
                case 'W': return new SetEscape(Complement(Word));
                case 's': return new SetEscape(Space.ToList());
                case 'S': return new SetEscape(Complement(Space));
                case 't': return new CharEscape(0x09);
                case 'n': return new CharEscape(0x0A);
                case 'v': return new CharEscape(0x0B);
                case 'f': return new CharEscape(0x0C);
                case 'r': return new CharEscape(0x0D);
                case '0' when Peek(0) is { } d && d is >= '0' and <= '9': throw new SyntaxError();
                case '0': return new CharEscape(0);
                case >= '1' and <= '9': throw new SyntaxError();
                case 'x': return new CharEscape(Hex(2));
                case 'u': return new CharEscape(UnicodeEscape());
                case '^' or '$' or '\\' or '.' or '*' or '+' or '?' or '(' or ')' or '[' or ']' or '{' or '}' or '|' or '/':
                    return new CharEscape(cp);
                case '-' when inClass: return new CharEscape(cp);
                default: throw new SyntaxError();
            }
        }

        static int? HexDigit(int? cp) => cp switch
        {
            >= '0' and <= '9' => cp - '0',
            >= 'a' and <= 'f' => cp - 'a' + 10,
            >= 'A' and <= 'F' => cp - 'A' + 10,
            _ => null,
        };

        int Hex(int digits)
        {
            int value = 0;
            for (int i = 0; i < digits; i++)
            {
                var d = HexDigit(Peek(0)) ?? throw new SyntaxError();
                pos++;
                value = value << 4 | d;
            }
            return value;
        }

        int UnicodeEscape()
        {
            int value;
            if (Eat('{'))
            {
                value = 0;
                int count = 0;
                while (HexDigit(Peek(0)) is { } d)
                {
                    pos++;
                    value = value * 16 + d;
                    count++;
                    if (value > MaxCodePoint)
                        throw new SyntaxError();
                }
                if (count == 0 || !Eat('}'))
                    throw new SyntaxError();
            }
            else
            {
                value = Hex(4);
            }
            if (value is >= 0xD800 and <= 0xDFFF)
                throw new SyntaxError();
            return value;
        }

        List<(int Start, int End)> Class()
        {
            var negated = Eat('^');
            var ranges = new List<(int, int)>();
            while (Peek(0) is { } cp0 && cp0 != ']')
            {
                var (firstSingle, firstRanges) = ClassAtom();
                if (Peek(0) != '-' || Peek(1) == ']')
                {
                    ranges.AddRange(firstRanges);
                    continue;
                }
                pos++;
                if (Peek(0) == '-')
                    throw new SyntaxError();
                var (secondSingle, _) = ClassAtom();
                if (firstSingle is { } a && secondSingle is { } b && a <= b)
                    ranges.Add((a, b));
                else
                    throw new SyntaxError();
            }
            if (!Eat(']') || ranges.Count == 0)
                throw new SyntaxError();
            var normalized = Normalize(ranges);
            return negated ? Complement(normalized) : normalized;
        }

        (int? Single, List<(int Start, int End)> Ranges) ClassAtom()
        {
            var cp = Peek(0) ?? throw new SyntaxError();
            if (cp == '\\')
            {
                pos++;
                return EscapeAt(true) switch
                {
                    CharEscape c => (c.Cp, [(c.Cp, c.Cp)]),
                    SetEscape s => (null, s.Ranges),
                    _ => throw new SyntaxError(),
                };
            }
            if (cp == '[' || (cp == '&' && Peek(1) == '&'))
                throw new SyntaxError();
            pos++;
            return (cp, [(cp, cp)]);
        }

        static bool IsQuantifierStart(int cp) => cp is '*' or '+' or '?' or '{';

        static string WordBoundary(bool negated) => negated
            ? $"(?:(?<={WordClass})(?={WordClass})|(?<!{WordClass})(?!{WordClass}))"
            : $"(?:(?<={WordClass})(?!{WordClass})|(?<!{WordClass})(?={WordClass}))";
    }
}
