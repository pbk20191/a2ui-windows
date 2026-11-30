using System.Globalization;
using System.Numerics;
using System.Text;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace A2ui.WinUI.Core;

/// <summary>Basic-catalog functions and <c>@index</c> (port of <c>functions.rs</c>). Formatting is
/// locale-neutral (en-US style), independent of the machine culture.</summary>
public static partial class Functions
{
    [GeneratedRegex(@"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}\z", RegexOptions.CultureInvariant)]
    private static partial Regex EmailRegex();

    public static JsonNode? Call(string name, JsonObject args, string? catalog, Scope scope, int depth)
    {
        if (depth > Scope.MaxDepth)
            return null;
        if (!name.StartsWith('@') && scope.Catalogs is { } catalogs)
        {
            var resolved = catalog ?? scope.Catalog ?? Protocol.BasicCatalogId;
            if (resolved != Protocol.BasicCatalogId && !(catalogs.TryGetValue(resolved, out var c) && c.Function(name) is not null))
                return Route(name, args, catalog, scope);
        }
        JsonNode? Arg(string key) => args.TryGetPropertyValue(key, out var v) ? Json.Clone(v) : null;
        string Text(string key) => Eval.Display(Arg(key));

        switch (name)
        {
            case "@index":
                if (scope.Index is { } index)
                    return Json.Float(index + (Eval.Number(Arg("offset")) ?? 0.0));
                scope.Fail("EXPRESSION_ERROR", "@index function can only be evaluated inside a collection template iteration scope.");
                return null;
            case "formatString":
                return Json.String(FormatString(Text("value"), scope.Local().InCatalog(catalog), depth));
            case "formatNumber":
            {
                if (Eval.Number(Arg("value")) is not { } value)
                    return null;
                var decimals = Eval.Number(Arg("decimals")) is { } d ? SaturatingUsize(d) : DefaultDecimals(value);
                var grouping = !args.ContainsKey("grouping") || Eval.Truthy(Arg("grouping"));
                return Json.String(FormatNumber(value, decimals, grouping));
            }
            case "formatCurrency":
            {
                if (Eval.Number(Arg("value")) is not { } value)
                    return null;
                var currency = Text("currency");
                var (symbol, minor) = CurrencySymbol(currency);
                var decimals = Eval.Number(Arg("decimals")) is { } d ? SaturatingUsize(d) : minor;
                var grouping = !args.ContainsKey("grouping") || Eval.Truthy(Arg("grouping"));
                var digits = FormatNumber(Math.Abs(value), decimals, grouping);
                var sign = value < 0 ? "-" : "";
                return Json.String(symbol is not null ? $"{sign}{symbol}{digits}" : $"{sign}{currency} {digits}");
            }
            case "formatDate":
            {
                if (ParseDate(Arg("value")) is not { } date)
                    return Json.String("");
                var format = Text("format");
                return Json.String(format switch
                {
                    "ISO" => IsoUtc(date),
                    "" => FormatDate(date, "yyyy-MM-dd"),
                    _ => FormatDate(date, format),
                });
            }
            case "pluralize":
            {
                var value = Eval.Number(Arg("value")) ?? 0.0;
                var category = value == 0 && args.ContainsKey("zero") ? "zero"
                    : value == 1 && args.ContainsKey("one") ? "one"
                    : value == 2 && args.ContainsKey("two") ? "two"
                    : "other";
                return Json.String(Text(category));
            }
            case "required":
            {
                var v = Arg("value");
                var ok = Json.IsNull(v) ? false
                    : Json.AsString(v) is { } s ? s.Trim().Length > 0
                    : v is JsonArray a ? a.Count > 0
                    : true;
                return Validation(ok, "This field is required.");
            }
            case "regex":
                try
                {
                    return Validation(RegexSubset.Test(Text("pattern"), Text("value"), scope.Regexes), "The value has an invalid format.");
                }
                catch (RegexRejectedException e)
                {
                    scope.Fail("EXPRESSION_ERROR", $"Invalid or unsafe regex pattern ({e.Reason})");
                    return null;
                }
            case "length":
            {
                var v = Arg("value");
                double len = v is JsonArray items ? items.Count : Eval.Display(v).EnumerateRunes().Count();
                var min = Eval.Number(Arg("min"));
                var max = Eval.Number(Arg("max"));
                var ok = (min is null || len >= min) && (max is null || len <= max);
                return Validation(ok, "The value has an invalid length.");
            }
            case "numeric":
            {
                var value = Eval.Number(Arg("value"));
                var min = Eval.Number(Arg("min"));
                var max = Eval.Number(Arg("max"));
                var ok = value is { } v && (min is null || v >= min) && (max is null || v <= max);
                return Validation(ok, "The value must be a number in range.");
            }
            case "email":
                return Validation(EmailRegex().IsMatch(Text("value")), "Enter a valid email address.");
            case "and":
            case "or":
            {
                if (!(args["values"] is JsonArray items && items.Count >= 2))
                {
                    scope.Fail("EXPRESSION_ERROR", $"{name} requires at least 2 values");
                    return null;
                }
                var values = items.Select(Eval.Truthy).ToList();
                return Json.Bool(name == "and" ? values.All(b => b) : values.Any(b => b));
            }
            case "not":
                return Json.Bool(!Eval.Truthy(Arg("value")));
            case "openUrl":
            {
                var url = Text("url");
                if (!scope.IsActivated)
                    scope.Fail("EXPRESSION_ERROR", "openUrl requires user activation");
                else if (url.Trim().Length > 0 && !UrlAllowed(url))
                    scope.Fail("EXPRESSION_ERROR", $"Unsupported URL scheme: {url}");
                return null;
            }
            default:
                return Route(name, args, catalog, scope);
        }
    }

    /// <summary>Rust's saturating <c>f64 as usize</c>.</summary>
    static int SaturatingUsize(double d) => double.IsNaN(d) || d <= 0 ? 0 : d >= int.MaxValue ? int.MaxValue : (int)d;

    static JsonNode? Route(string name, JsonObject args, string? catalog, Scope scope)
    {
        if (name.StartsWith('@'))
        {
            scope.Fail("EXPRESSION_ERROR", $"Unknown system function: {name}");
            return null;
        }
        if (scope.Agent is not { } calls)
        {
            scope.Fail("EXPRESSION_ERROR", $"Unknown function: {name}");
            return null;
        }
        if ((catalog ?? scope.Catalog) is not { } catalogId)
        {
            scope.Fail("CATALOG_ERROR", $"{name}: the call names no catalogId and the surface has no default catalog");
            return null;
        }
        if (scope.Catalogs is null || !scope.Catalogs.TryGetValue(catalogId, out var declared))
        {
            scope.Fail("CATALOG_ERROR", $"{name}: catalog {catalogId} is not available");
            return null;
        }
        var argsCopy = (JsonObject)args.DeepClone();
        if (declared.Function(name) is { } function)
        {
            string? refused = function.Callers == Callers.AgentOnly
                ? $"{name} may only be called by the agent (allowedCallers: agentOnly)"
                : function.RequiresActivation && !scope.IsActivated
                    ? $"{name} requires user activation"
                    : declared.CheckArgs(function, argsCopy) is { } e ? $"Validation failed for function '{name}': {e}" : null;
            if (refused is not null)
            {
                scope.Fail("EXPRESSION_ERROR", refused);
                scope.AddBlock(Block.Failed);
                return null;
            }
        }
        var call = AgentCalls.CallFunction(name, catalogId, argsCopy);
        var block = Block.None;
        JsonNode? value;
        if (scope.IsActivated && scope.ActionId is { } action)
        {
            value = calls.ForAction(action, call, ref block);
        }
        else if (scope.IsActivated)
        {
            calls.Fire(call);
            block = Block.Pending;
            value = null;
        }
        else
        {
            value = calls.Reactive(call, scope.IsFresh, ref block);
        }
        scope.AddBlock(block);
        return value;
    }

    /// <summary>Schemes <c>openUrl</c> may open.</summary>
    public static bool UrlAllowed(string url)
    {
        var t = url.Trim();
        var colon = t.IndexOf(':');
        var scheme = colon >= 0 ? t[..colon].ToLowerInvariant() : "";
        return scheme is "http" or "https" or "mailto" or "tel";
    }

    static JsonNode Validation(bool valid, string message) => valid
        ? Json.Object(("valid", Json.Bool(true)))
        : Json.Object(("valid", Json.Bool(false)), ("message", Json.String(message)), ("severity", Json.String("error")));

    // ── formatString ─────────────────────────────────────────────────────────────

    static string FormatString(string template, Scope scope, int depth)
    {
        var chars = template.EnumerateRunes().Select(r => r.Value).ToArray();
        var output = new StringBuilder();
        int i = 0;
        while (i < chars.Length)
        {
            if (chars[i] == '\\' && At(chars, i + 1) == '$' && At(chars, i + 2) == '{')
            {
                output.Append("${");
                i += 3;
            }
            else if (chars[i] == '$' && At(chars, i + 1) == '{')
            {
                if (MatchingBrace(chars, i + 1) is { } end)
                {
                    var expr = FromCodePoints(chars, i + 2, end);
                    output.Append(Eval.Display(EvalExpression(expr.Trim(), scope, depth + 1)));
                    i = end + 1;
                }
                else
                {
                    scope.Fail("EXPRESSION_ERROR", $"Unclosed interpolation in {RustDebug(template)}");
                    output.Append(FromCodePoints(chars, i, chars.Length));
                    break;
                }
            }
            else
            {
                output.Append(char.ConvertFromUtf32(chars[i]));
                i++;
            }
        }
        return output.ToString();
    }

    static int At(int[] chars, int i) => i < chars.Length ? chars[i] : -1;

    static string FromCodePoints(int[] chars, int from, int to)
    {
        var sb = new StringBuilder();
        for (int i = from; i < to; i++)
            sb.Append(char.ConvertFromUtf32(chars[i]));
        return sb.ToString();
    }

    static string RustDebug(string s) => Json.Write(Json.String(s));

    static int? MatchingBrace(int[] chars, int open)
    {
        int level = 0;
        int? quote = null;
        for (int i = open; i < chars.Length; i++)
        {
            int c = chars[i];
            if (quote is { } q)
            {
                if (c == q)
                    quote = null;
                continue;
            }
            switch (c)
            {
                case '\'' or '"':
                    quote = c;
                    break;
                case '{':
                    level++;
                    break;
                case '}':
                    level--;
                    if (level == 0)
                        return i;
                    break;
            }
        }
        return null;
    }

    static JsonNode? EvalExpression(string expr, Scope scope, int depth)
    {
        if (depth > Scope.MaxDepth)
            return null;
        var open = expr.IndexOf('(');
        if (open < 0)
            return scope.Read(expr);
        if (!expr.EndsWith(')'))
            return null;
        var name = expr[..open].Trim();
        var args = new JsonObject();
        foreach (var part in SplitArgs(expr[(open + 1)..^1]))
        {
            var colon = part.IndexOf(':');
            if (colon < 0)
                continue;
            args[part[..colon].Trim()] = LiteralArg(part[(colon + 1)..].Trim(), scope, depth);
        }
        return Call(name, args, null, scope, depth);
    }

    static List<string> SplitArgs(string text)
    {
        var parts = new List<string>();
        var current = new StringBuilder();
        int level = 0;
        char? quote = null;
        foreach (var c in text)
        {
            if (quote is { } q)
            {
                if (c == q)
                    quote = null;
                current.Append(c);
                continue;
            }
            switch (c)
            {
                case '\'' or '"':
                    quote = c;
                    current.Append(c);
                    break;
                case '{' or '(':
                    level++;
                    current.Append(c);
                    break;
                case '}' or ')':
                    level--;
                    current.Append(c);
                    break;
                case ',' when level == 0:
                    parts.Add(current.ToString());
                    current.Clear();
                    break;
                default:
                    current.Append(c);
                    break;
            }
        }
        if (current.ToString().Trim().Length > 0)
            parts.Add(current.ToString());
        return parts;
    }

    static JsonNode? LiteralArg(string raw, Scope scope, int depth)
    {
        if (raw.StartsWith("${", StringComparison.Ordinal) && raw.EndsWith('}') && raw.Length >= 3)
            return EvalExpression(raw[2..^1].Trim(), scope, depth + 1);
        foreach (var q in new[] { '\'', '"' })
        {
            if (raw.Length >= 2 && raw[0] == q && raw[^1] == q)
                return Json.String(raw[1..^1]);
        }
        switch (raw)
        {
            case "true": return Json.Bool(true);
            case "false": return Json.Bool(false);
            case "null": return null;
        }
        if (RustF64.Parse(raw) is { } n)
            return Json.Float(n);
        return scope.Read(raw);
    }

    // ── numbers and currency ─────────────────────────────────────────────────────

    static int DefaultDecimals(double value) => value % 1 == 0 ? 0 : 2;

    internal static string FormatNumber(double value, int decimals, bool grouping)
    {
        decimals = Math.Min(decimals, 10);
        var text = FormatFixed(Math.Abs(value), decimals);
        var dot = text.IndexOf('.');
        var intPart = dot >= 0 ? text[..dot] : text;
        var frac = dot >= 0 ? text[(dot + 1)..] : null;
        var grouped = new StringBuilder();
        for (int i = 0; i < intPart.Length; i++)
        {
            if (grouping && i > 0 && (intPart.Length - i) % 3 == 0)
                grouped.Append(',');
            grouped.Append(intPart[i]);
        }
        var nonzero = (grouped.ToString() + (frac ?? "")).Any(c => c is >= '1' and <= '9');
        var sign = value < 0 && nonzero ? "-" : "";
        return frac is not null ? $"{sign}{grouped}.{frac}" : $"{sign}{grouped}";
    }

    /// <summary>Rust's <c>format!("{:.*}", decimals, value)</c> for a non-negative finite value: the exact
    /// binary value rounded half to even. Infinity and NaN as Rust writes them.</summary>
    internal static string FormatFixed(double value, int decimals)
    {
        if (double.IsNaN(value))
            return "NaN";
        if (double.IsInfinity(value))
            return value > 0 ? "inf" : "-inf";
        long bits = BitConverter.DoubleToInt64Bits(value);
        bool negative = bits < 0;
        int exponent = (int)((bits >> 52) & 0x7FF);
        long mantissa = bits & 0xFFFFFFFFFFFFFL;
        if (exponent == 0)
            exponent++;
        else
            mantissa |= 1L << 52;
        exponent -= 1075;
        // value = mantissa * 2^exponent; scaled = value * 10^decimals as a fraction num/den.
        BigInteger num = mantissa;
        BigInteger den = BigInteger.One;
        if (exponent > 0)
            num <<= exponent;
        else
            den <<= -exponent;
        num *= BigInteger.Pow(10, decimals);
        var q = BigInteger.DivRem(num, den, out var rem);
        var twice = rem * 2;
        if (twice > den || (twice == den && !q.IsEven))
            q += 1;
        var digits = q.ToString(CultureInfo.InvariantCulture);
        if (decimals > 0)
        {
            if (digits.Length <= decimals)
                digits = new string('0', decimals - digits.Length + 1) + digits;
            digits = digits[..^decimals] + "." + digits[^decimals..];
        }
        return (negative ? "-" : "") + digits;
    }

    static (string? Symbol, int Minor) CurrencySymbol(string code) => code.ToUpperInvariant() switch
    {
        "USD" => ("$", 2),
        "EUR" => ("€", 2),
        "GBP" => ("£", 2),
        "JPY" => ("¥", 0),
        "KRW" => ("₩", 0),
        "CNY" => ("CN¥", 2),
        "INR" => ("₹", 2),
        _ => (null, 2),
    };

    // ── dates ────────────────────────────────────────────────────────────────────

    internal sealed record Date(long Year, int Month, int Day, int Hour, int Minute, int Second, int Millis, int? Offset);

    internal static Date? ParseDate(JsonNode? value)
    {
        if (Json.IsNumber(value))
        {
            if (Json.AsDouble(value) is not { } f)
                return null;
            long millis = SaturatingI64(f);
            long secs = FloorDiv(millis, 1000);
            var (year, month, day) = CivilFromDays(FloorDiv(secs, 86_400));
            int rem = (int)FloorMod(secs, 86_400);
            return new Date(year, month, day, rem / 3600, rem % 3600 / 60, rem % 60, (int)FloorMod(millis, 1000), 0);
        }
        if (Json.AsString(value) is not { } raw)
            return null;
        var s = raw.Trim();
        // The Rust code slices bytes; every accepted form is ASCII, so non-ASCII text cannot parse.
        if (s.Any(c => c > 0x7F))
            return null;
        uint? Num(string t, int from, int to) =>
            to <= t.Length && from <= to && uint.TryParse(t.AsSpan(from, to - from), NumberStyles.None, CultureInfo.InvariantCulture, out var n) ? n : null;
        if (s.Length < 4 || !long.TryParse(s.AsSpan(0, 4), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var y))
            return null;
        if (s.Length < 8 || s[4] != '-' || s[7] != '-')
            return null;
        if (Num(s, 5, 7) is not { } mo || Num(s, 8, 10) is not { } d)
            return null;
        int hour = 0, minute = 0, second = 0, ms = 0;
        var rest = s[10..];
        if (rest.StartsWith('T') || rest.StartsWith(' '))
        {
            var time = rest[1..];
            if (time.Length < 3 || time[2] != ':')
                return null;
            if (Num(time, 0, 2) is not { } h || Num(time, 3, 5) is not { } mi)
                return null;
            hour = (int)h;
            minute = (int)mi;
            rest = time[5..];
            if (rest.StartsWith(':'))
            {
                var seconds = rest[1..];
                if (seconds.Length < 2 || !uint.TryParse(seconds.AsSpan(0, 2), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var sec))
                    return null;
                second = (int)sec;
                rest = seconds[2..];
                if (rest.StartsWith('.'))
                {
                    var fraction = rest[1..];
                    var digits = fraction.TakeWhile(char.IsAsciiDigit).Count();
                    if (digits == 0)
                        return null;
                    ms = int.Parse(fraction[..Math.Min(digits, 3)].PadRight(3, '0'), CultureInfo.InvariantCulture);
                    rest = fraction[digits..];
                }
            }
        }
        int? offset;
        if (rest.Length == 0)
            offset = null;
        else if (rest is "Z" or "z")
            offset = 0;
        else
        {
            if (rest.Length < 1)
                return null;
            int sign = rest[0] switch { '+' => 1, '-' => -1, _ => 0 };
            if (sign == 0)
                return null;
            if (rest.Length < 3 || !int.TryParse(rest.AsSpan(1, 2), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var oh))
                return null;
            var mins = rest[3..].TrimStart(':');
            int om = 0;
            if (mins.Length > 0 && !int.TryParse(mins, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out om))
                return null;
            offset = sign * (oh * 60 + om);
        }
        if (mo is < 1 or > 12 || d < 1 || d > DaysInMonth(y, (int)mo) || hour > 23 || minute > 59 || second > 59)
            return null;
        return new Date(y, (int)mo, (int)d, hour, minute, second, ms, offset);
    }

    static long SaturatingI64(double f) => double.IsNaN(f) ? 0 : f >= 9.2233720368547758e18 ? long.MaxValue : f <= -9.2233720368547758e18 ? long.MinValue : (long)f;
    static long FloorDiv(long a, long b) => (long)Math.Floor((decimal)a / b);
    static long FloorMod(long a, long b) => ((a % b) + b) % b;

    static int DaysInMonth(long year, int month) => month switch
    {
        2 when year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 or 6 or 9 or 11 => 30,
        _ => 31,
    };

    static long DaysFromCivil(long year, int month, int day)
    {
        var y = month <= 2 ? year - 1 : year;
        var era = FloorDiv(y, 400);
        var yoe = FloorMod(y, 400);
        long mp = (month + 9) % 12;
        var doy = (153 * mp + 2) / 5 + day - 1;
        var doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        return era * 146_097 + doe - 719_468;
    }

    static string IsoUtc(Date date)
    {
        var seconds = DaysFromCivil(date.Year, date.Month, date.Day) * 86_400
            + (date.Hour * 3600 + date.Minute * 60 + date.Second)
            - (long)(date.Offset ?? 0) * 60;
        var (year, month, day) = CivilFromDays(FloorDiv(seconds, 86_400));
        var rem = FloorMod(seconds, 86_400);
        return string.Create(CultureInfo.InvariantCulture,
            $"{Pad(year, 4)}-{month:00}-{day:00}T{rem / 3600:00}:{rem % 3600 / 60:00}:{rem % 60:00}.{date.Millis:000}Z");
    }

    /// <summary>Rust's <c>{:04}</c> for a signed integer: the sign counts toward the width.</summary>
    static string Pad(long value, int width)
    {
        if (value >= 0)
            return value.ToString(CultureInfo.InvariantCulture).PadLeft(width, '0');
        return "-" + (-value).ToString(CultureInfo.InvariantCulture).PadLeft(width - 1, '0');
    }

    /// <summary>Days since 1970-01-01 → (year, month, day).</summary>
    public static (long Year, int Month, int Day) CivilFromDays(long days)
    {
        var z = days + 719_468;
        var era = FloorDiv(z, 146_097);
        var doe = FloorMod(z, 146_097);
        var yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        var doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        var mp = (5 * doy + 2) / 153;
        var day = (int)(doy - (153 * mp + 2) / 5 + 1);
        var month = (int)(mp < 10 ? mp + 3 : mp - 9);
        var year = yoe + era * 400 + (month <= 2 ? 1 : 0);
        return (year, month, day);
    }

    static readonly string[] Months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    static readonly string[] Weekdays = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

    static int Weekday(Date date)
    {
        long[] t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        var y = date.Month < 3 ? date.Year - 1 : date.Year;
        return (int)FloorMod(y + FloorDiv(y, 4) - FloorDiv(y, 100) + FloorDiv(y, 400) + t[date.Month - 1] + date.Day, 7);
    }

    internal static string FormatDate(Date date, string pattern)
    {
        var chars = pattern.EnumerateRunes().Select(r => r.Value).ToArray();
        var output = new StringBuilder();
        int i = 0;
        var inv = CultureInfo.InvariantCulture;
        while (i < chars.Length)
        {
            int c = chars[i];
            if (c == '\'')
            {
                int j = i + 1;
                if (At(chars, j) == '\'')
                {
                    output.Append('\'');
                    i += 2;
                    continue;
                }
                while (j < chars.Length && chars[j] != '\'')
                {
                    output.Append(char.ConvertFromUtf32(chars[j]));
                    j++;
                }
                i = j + 1;
                continue;
            }
            int n = 1;
            while (At(chars, i + n) == c)
                n++;
            var hour12 = date.Hour % 12 == 0 ? 12 : date.Hour % 12;
            switch ((char)c)
            {
                case 'y' when n == 2: output.Append(FloorMod(date.Year, 100).ToString("00", inv)); break;
                case 'y': output.Append(date.Year.ToString(inv)); break;
                case 'M' when n == 1: output.Append(date.Month.ToString(inv)); break;
                case 'M' when n == 2: output.Append(date.Month.ToString("00", inv)); break;
                case 'M' when n == 3: output.Append(Months[date.Month - 1][..3]); break;
                case 'M': output.Append(Months[date.Month - 1]); break;
                case 'd' when n == 1: output.Append(date.Day.ToString(inv)); break;
                case 'd': output.Append(date.Day.ToString("00", inv)); break;
                case 'E' when n <= 3: output.Append(Weekdays[Weekday(date)][..3]); break;
                case 'E': output.Append(Weekdays[Weekday(date)]); break;
                case 'H' when n == 1: output.Append(date.Hour.ToString(inv)); break;
                case 'H': output.Append(date.Hour.ToString("00", inv)); break;
                case 'h' when n == 1: output.Append(hour12.ToString(inv)); break;
                case 'h': output.Append(hour12.ToString("00", inv)); break;
                case 'm' when n == 1: output.Append(date.Minute.ToString(inv)); break;
                case 'm': output.Append(date.Minute.ToString("00", inv)); break;
                case 's' when n == 1: output.Append(date.Second.ToString(inv)); break;
                case 's': output.Append(date.Second.ToString("00", inv)); break;
                case 'a': output.Append(date.Hour < 12 ? "AM" : "PM"); break;
                default:
                    for (int k = 0; k < n; k++)
                        output.Append(char.ConvertFromUtf32(c));
                    break;
            }
            i += n;
        }
        return output.ToString();
    }
}
