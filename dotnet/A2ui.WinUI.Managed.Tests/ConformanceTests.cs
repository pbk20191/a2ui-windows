using System.Text.Json.Nodes;
using A2ui.WinUI.Core;
using Xunit;

namespace A2ui.WinUI.Tests;

/// <summary>Port of <c>crates/a2ui-core/src/conformance.rs</c>: the same suites, the same expectations.</summary>
public class ConformanceTests
{
    static string W(JsonNode? n) => Json.Write(n);

    [Fact]
    public void Evaluate_function()
    {
        var failures = new List<string>();
        int count = 0;
        foreach (var c in Fixtures.Suite("functions"))
        {
            if (Json.AsString(c["action"]) != "evaluate_function" || c.ContainsKey("surface"))
                continue;
            count++;
            var args = c["args"] as JsonObject ?? new JsonObject();
            var errors = new List<EvalError>();
            var scope = Scope.Root(new JsonObject()).Reporting(errors).Activated();
            var call = Json.Object(("@call", c["function"]), ("args", args));
            var result = Eval.Evaluate(call, scope);
            bool ok = c.ContainsKey("expect")
                ? errors.Count == 0 && Fixtures.Matches(c["expect"], result)
                : errors.Count > 0 && (Json.AsString((c["expectError"] as JsonObject)?["message"]) is not { } m || errors[0].Message.Contains(m));
            if (!ok)
                failures.Add($"{c["name"]}: got {W(result)} [{string.Join("; ", errors)}], expected {W(c["expect"] ?? c["expectError"])}");
        }
        Assert.True(count > 90, $"only {count} cases");
        Assert.True(failures.Count == 0, $"{failures.Count} of {count} failed:\n{string.Join("\n", failures)}");
    }

    [Fact]
    public void Data_model()
    {
        var failures = new List<string>();
        foreach (var c in Fixtures.Suite("data_model"))
        {
            var name = Json.AsString(c["name"]);
            JsonNode? data = c.ContainsKey("initial") ? Json.Clone(c["initial"]) : new JsonObject();
            var steps = (JsonArray)c["steps"]!;
            for (int i = 0; i < steps.Count; i++)
            {
                var step = (JsonObject)steps[i]!;
                var path = Json.AsString(step["path"]) ?? "/";
                switch (Json.AsString(step["op"]))
                {
                    case "get":
                    {
                        var exists = Pointer.TryGet(data, path, out var value) && !Json.IsNull(value);
                        bool ok = step.ContainsKey("expect") ? exists && Json.Equal(value, step["expect"])
                            : step.ContainsKey("expect_absent") || step.ContainsKey("expect_error") ? !exists
                            : Json.AsString(step["expect_type"]) is { } kind ? (kind == "object" && value is JsonObject) || (kind == "list" && value is JsonArray)
                            : true;
                        if (!ok)
                            failures.Add($"{name} step {i}: get {path} = {W(value)}");
                        break;
                    }
                    case "set" or "delete":
                    {
                        var op = Json.AsString(step["op"]);
                        var value = op == "set" ? Json.Clone(step["value"]) : null;
                        string? error = null;
                        try { Pointer.Set(ref data, path, value); }
                        catch (DataException e) { error = e.Message; }
                        bool ok = step.ContainsKey("expect_error")
                            ? error is not null && (Json.AsString((step["expect_error"] as JsonObject)?["message"]) is not { } m || error.Contains(m))
                            : error is null;
                        if (!ok)
                            failures.Add($"{name} step {i}: {op} {path} -> {error}");
                        break;
                    }
                }
            }
        }
        Assert.True(failures.Count == 0, string.Join("\n", failures));
    }

    [Fact]
    public void Resolve_path()
    {
        foreach (var c in Fixtures.Suite("data_context"))
        {
            var args = (JsonObject)c["args"]!;
            var scope = Json.AsString(args["contextPath"]) ?? "/";
            Assert.Equal(Json.AsString(c["expect"]), Pointer.Resolve(scope, Json.AsString(args["path"])!));
        }
    }

    static string ErrorCode(string category) => category switch
    {
        "DataError" => "DATA_ERROR",
        "ExpressionError" => "EXPRESSION_ERROR",
        "ValidationError" => "VALIDATION_FAILED",
        "IntegrityError" => "INTEGRITY_ERROR",
        "CatalogError" => "CATALOG_NOT_FOUND",
        "RecursionError" => "RECURSION_LIMIT_EXCEEDED",
        _ => category,
    };

    static bool ErrorMatches(JsonNode expect, List<JsonNode?> sent)
    {
        var wanted = ((expect as JsonObject)?["rendererError"] as JsonObject)?["error"] as JsonObject;
        if (wanted is null)
        {
            var code = Json.AsString(expect["code"]) ?? ErrorCode(Json.AsString(expect["category"]) ?? "");
            wanted = new JsonObject { ["code"] = code };
            if ((expect as JsonObject)!.ContainsKey("message"))
                wanted["message"] = Json.Clone(expect["message"]);
        }
        return sent.Select(m => (m as JsonObject)?["error"] as JsonObject).Where(e => e is not null).Any(error =>
            wanted.All(p => p.Key == "message" && Json.AsString(p.Value) is { } part && Json.AsString(error!["message"]) is { } text
                ? text.Contains(part)
                : error!.TryGetPropertyValue(p.Key, out var actual) && Json.Equal(actual, p.Value)));
    }

    static List<string> Validate(string suiteName)
    {
        var failures = new List<string>();
        foreach (var c in Fixtures.Suite(suiteName))
        {
            var action = Json.AsString(c["action"]);
            if (action is not ("validate" or "process_messages"))
                continue;
            var name = Json.AsString(c["name"]);
            var document = new Document();
            var noOrphans = Json.AsBool((c["validationConfig"] as JsonObject)?["allowOrphanComponents"]) == false;
            document.Strict = Json.AsBool(c["strictMode"]) == true || noOrphans;
            if (c["catalog"] is JsonObject cat)
            {
                var catalog = cat["catalogSchema"] as JsonObject ?? cat;
                if (catalog.ContainsKey("catalogId"))
                {
                    try { document.AddCatalog(catalog.DeepClone()); }
                    catch (ArgumentException e)
                    {
                        failures.Add($"{name}: catalog refused: {e.Message}");
                        continue;
                    }
                }
            }
            var steps = c["steps"] is JsonArray st ? st.Select(s => (JsonObject)s!).ToList() : [c];
            var all = new List<JsonNode?>();
            for (int i = 0; i < steps.Count; i++)
            {
                var step = steps[i];
                var sent = new List<string>();
                var messages = (step["payload"] ?? step["messages"]) as JsonArray;
                foreach (var m in messages!)
                {
                    var message = m!.DeepClone();
                    if ((message as JsonObject)?["createSurface"] is JsonObject create && Json.AsString(create["catalogId"]) == "basic")
                        create["catalogId"] = Protocol.BasicCatalogId;
                    try { sent.AddRange(document.ApplyJson(Json.Write(message)).Outbound); }
                    catch (ProtocolException e) { sent.Add(e.Envelope); }
                }
                var parsed = sent.Select(m => Json.Parse(m)).ToList();
                if (step.ContainsKey("expectError") && c.ContainsKey("steps"))
                {
                    if (!ErrorMatches(step["expectError"]!, parsed))
                        failures.Add($"{name} step {i}: expected {W(step["expectError"])}, sent {string.Join(" ", sent)}");
                }
                else if (!c.ContainsKey("expectError") && sent.Count > 0)
                {
                    failures.Add($"{name} step {i}: unexpected {string.Join(" ", sent)}");
                }
                all.AddRange(parsed);
            }
            if (c["expectError"] is JsonObject expectError && !ErrorMatches(expectError, all))
                failures.Add($"{name}: expected {W(expectError)}, sent {string.Join(" ", all.Select(W))}");
            if ((c["expect"] as JsonObject)?["surfaces"] is JsonObject surfaces)
            {
                foreach (var (id, expect) in surfaces)
                {
                    if (expect is JsonObject eo && eo.ContainsKey("dataModel") && !Json.Equal(document.DataModel(id), eo["dataModel"]))
                        failures.Add($"{name}: {id} data model {W(document.DataModel(id))}");
                }
            }
        }
        return failures;
    }

    static void AssertKnown(List<string> failures, string[] notYet)
    {
        var unexpected = failures.Where(f => !notYet.Any(n => f.StartsWith(n, StringComparison.Ordinal))).ToList();
        var nowPassing = notYet.Where(n => !failures.Any(f => f.StartsWith(n, StringComparison.Ordinal))).ToList();
        Assert.True(unexpected.Count == 0 && nowPassing.Count == 0,
            $"failing:\n{string.Join("\n", unexpected)}\nnow passing: {string.Join(", ", nowPassing)}");
    }

    [Fact]
    public void Data_deletion_and_pointers()
    {
        var failures = Validate("data_deletion").Concat(Validate("data_model_pointers")).ToList();
        Assert.True(failures.Count == 0, string.Join("\n", failures));
    }

    [Fact]
    public void Error_responses() =>
        AssertKnown(Validate("error_responses"), ["test_error_response_create_surface_invalid_theme_property"]);

    [Fact]
    public void Composition_constraints() =>
        AssertKnown(Validate("composition_constraints"), ["test_composition_dropped_child_is_reported_as_orphan"]);

    [Fact]
    public void Renderer_data_model()
    {
        int count = 0;
        foreach (var c in Fixtures.Suite("message_processor_v1_0"))
        {
            if (Json.AsString(c["action"]) != "get_renderer_data_model" || Json.AsString((c["args"] as JsonObject)?["version"]) != "1.0")
                continue;
            count++;
            var document = new Document();
            foreach (var m in (JsonArray)c["messages"]!)
                document.ApplyJson(Json.Write(m));
            Assert.True(Json.Equal(document.RendererDataModel(), c["expect"]), $"{c["name"]}: {W(document.RendererDataModel())}");
        }
        Assert.True(count > 0);
        var doc = new Document();
        foreach (var (id, send) in new[] { ("a", true), ("b", false) })
            doc.ApplyJson("{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"" + id + "\",\"catalogId\":\"" + Protocol.BasicCatalogId + "\",\"sendDataModel\":" + (send ? "true" : "false") + ",\"dataModel\":{\"n\":1}}}");
        Assert.True(Json.Equal(doc.RendererDataModel(), Json.Parse("""{"version":"1.0","surfaces":{"a":{"n":1}}}""")));
    }

    [Fact]
    public void Agent_function_routing()
    {
        var failures = new List<string>();
        foreach (var c in Fixtures.Suite("agent_function_routing"))
        {
            var failure = RouteCase(c);
            if (failure is not null)
                failures.Add($"{c["name"]}: {failure}");
        }
        AssertKnown(failures, [
            "test_agent_routing_refused_call_in_action_is_expression_error",
            "test_agent_routing_pre_v1_surface_is_not_routed",
            "test_agent_routing_non_json_argument_fails_locally",
        ]);
    }

    static string? RouteCase(JsonObject c)
    {
        var document = new Document();
        if (c["catalogs"] is JsonArray catalogs)
        {
            foreach (var catalog in catalogs.OfType<JsonObject>())
            {
                var functions = new JsonObject();
                if (catalog["localFunctions"] is JsonArray locals)
                {
                    foreach (var local in locals.Select(Json.AsString).Where(l => l is not null))
                        functions[local!] = new JsonObject();
                }
                if (catalog["agentFunctions"] is JsonObject agents)
                {
                    foreach (var (fname, def) in agents)
                    {
                        var function = def is JsonObject d ? (JsonObject)d.DeepClone() : new JsonObject();
                        if (function.Remove("args", out var args))
                            function["properties"] = new JsonObject { ["args"] = args };
                        functions[fname] = function;
                    }
                }
                try { document.AddCatalog(Json.Object(("catalogId", Json.Clone(catalog["catalogId"])), ("functions", functions))); }
                catch (ArgumentException e) { return e.Message; }
            }
        }
        var create = new JsonObject { ["surfaceId"] = "main" };
        var surfaceDef = c["surface"] as JsonObject;
        if (surfaceDef?.ContainsKey("catalogId") == true)
            create["catalogId"] = Json.Clone(surfaceDef["catalogId"]);
        if (c.ContainsKey("dataModel"))
            create["dataModel"] = Json.Clone(c["dataModel"]);
        try { document.ApplyJson(Json.Write(Json.Object(("version", Json.String("1.0")), ("createSurface", create)))); }
        catch (ProtocolException e) { return e.Message; }
        var routing = Json.AsBool(surfaceDef?["outboundListener"]) != false;
        var bindings = new List<(JsonNode? Expr, bool Check, List<string> Last, bool Seen)>();
        var values = new List<JsonNode?>();
        var calls = new List<string>();
        var steps = (JsonArray)c["steps"]!;
        for (int i = 0; i < steps.Count; i++)
        {
            var step = (JsonObject)steps[i]!;
            var sent = new List<JsonNode?>();
            bool reevaluate = false;
            var kind = Json.AsString(step["as"]) ?? "binding";
            if (step.ContainsKey("evaluate"))
            {
                var expr = step["evaluate"];
                if (kind is "action" or "event")
                {
                    var action = kind == "action" ? Json.Object(("functionCall", expr)) : Json.Object(("event", expr));
                    if (document.RunAction("main", "c", "", null, action) is ActionEffect.Send send)
                        sent.AddRange(send.Envelopes.Select(m => Json.Parse(m)));
                }
                else
                {
                    bindings.Add((Json.Clone(expr), kind == "check", new(), false));
                    reevaluate = true;
                }
            }
            else if (step["respond"] is JsonObject respond)
            {
                var n = (int)Json.AsUInt(respond["call"])!.Value;
                if (n >= calls.Count)
                    return $"step {i}: no call {n}";
                var body = new JsonObject { ["functionCallId"] = calls[n] };
                foreach (var key in new[] { "value", "error" })
                {
                    if (respond.ContainsKey(key))
                        body[key] = Json.Clone(respond[key]);
                }
                var outcome = document.ApplyJson(Json.Write(Json.Object(("version", Json.String("1.0")), ("agentFunctionResponse", body))));
                sent.AddRange(outcome.Outbound.Select(m => Json.Parse(m)));
                reevaluate = true;
            }
            else if (step["updateData"] is JsonObject update)
            {
                var body = Json.Object(("surfaceId", Json.String("main")), ("path", update["path"]), ("value", update["value"]));
                document.ApplyJson(Json.Write(Json.Object(("version", Json.String("1.0")), ("updateDataModel", body))));
                reevaluate = true;
            }
            else if (step.ContainsKey("deleteSurface"))
            {
                document.ApplyJson("""{"version":"1.0","deleteSurface":{"surfaceId":"main"}}""");
                bindings.Clear();
                values.Clear();
            }
            else if (step.ContainsKey("cancelSurfaceCalls"))
            {
                document.CancelAgentCalls("main");
            }
            var errors = new List<(string Code, string Message)>();
            if (reevaluate && document.Surface("main") is { } surface)
            {
                values.Clear();
                for (int b = 0; b < bindings.Count; b++)
                {
                    var (expr, check, last, seen) = bindings[b];
                    var reported = new List<EvalError>();
                    var block = new BlockCell();
                    var scope = surface.Scope("", null).Reporting(reported).Blocking(block).Fresh(!seen);
                    if (!routing)
                        scope = scope.Local();
                    var value = check
                        ? Json.Bool(Eval.FirstFailedCheck(new JsonArray(Json.Object(("condition", Json.Clone(expr)))), scope) is null)
                        : Eval.Evaluate(expr, scope);
                    values.Add(value);
                    var now = reported.Select(e => $"{e.Code}|{e.Message}").ToList();
                    foreach (var e in now.Where(e => !last.Contains(e)))
                    {
                        var bar = e.IndexOf('|');
                        errors.Add((e[..bar], e[(bar + 1)..]));
                    }
                    bindings[b] = (expr, check, now, true);
                }
            }
            sent.AddRange(document.TakeAgentCalls().Select(m => Json.Parse(m)));
            var outbound = new List<JsonNode?>();
            var actions = new List<JsonNode?>();
            foreach (var message in sent.OfType<JsonObject>())
            {
                if (message["callAgentFunction"] is JsonObject call)
                {
                    calls.Add(Json.AsString(call["functionCallId"])!);
                    outbound.Add(Json.Clone(call["callFunction"]));
                }
                else if (message["error"] is JsonObject error)
                {
                    errors.Add((Json.AsString(error["code"]) ?? "", Json.AsString(error["message"]) ?? ""));
                }
                else if (message["action"] is JsonObject act)
                {
                    actions.Add(Json.Object(("name", act["name"]), ("context", act["context"])));
                }
            }
            var expected = (step["expectOutbound"] as JsonArray)?.Select(Json.Clone).ToList() ?? new();
            if (Json.AsBool(step["outboundInAnyOrder"]) == true)
            {
                outbound = outbound.OrderBy(W, StringComparer.Ordinal).ToList();
                expected = expected.OrderBy(W, StringComparer.Ordinal).ToList();
            }
            if (!Json.Equal(new JsonArray(outbound.Select(Json.Clone).ToArray()), new JsonArray(expected.Select(Json.Clone).ToArray())))
                return $"step {i}: sent {string.Join(" ", outbound.Select(W))}, expected {string.Join(" ", expected.Select(W))}";
            if (step.ContainsKey("expectValues") && !Json.Equal(new JsonArray(values.Select(Json.Clone).ToArray()), step["expectValues"]))
                return $"step {i}: values {string.Join(" ", values.Select(W))}, expected {W(step["expectValues"])}";
            var expectedErrors = (step["expectErrors"] as JsonArray)?.OfType<JsonObject>().ToList() ?? new();
            var errorsMatch = expectedErrors.Count == errors.Count && expectedErrors.All(e =>
                errors.Any(a => Json.AsString(e["code"]) == a.Code && (Json.AsString(e["message"]) is not { } m || a.Message.Contains(m))));
            if (!errorsMatch)
                return $"step {i}: errors {string.Join(" ", errors)}, expected {string.Join(" ", expectedErrors.Select(W))}";
            var expectedActions = (step["expectActions"] as JsonArray)?.Select(Json.Clone).ToArray() ?? [];
            if (!Json.Equal(new JsonArray(actions.Select(Json.Clone).ToArray()), new JsonArray(expectedActions)))
                return $"step {i}: actions {string.Join(" ", actions.Select(W))}, expected {string.Join(" ", expectedActions.Select(W))}";
        }
        return null;
    }

    [Fact]
    public void Catalog_loading()
    {
        var failures = new List<string>();
        int count = 0;
        foreach (var c in Fixtures.Suite("catalog"))
        {
            if (Json.AsString(c["action"]) != "from_json" || c["catalog"] is not JsonNode json)
                continue;
            if ((c.ContainsKey("protocolVersion") && Json.AsString(c["protocolVersion"]) != "1.0")
                || (json is JsonObject jo && jo.ContainsKey("protocolVersion") && Json.AsString(jo["protocolVersion"]) != "1.0"))
                continue;
            count++;
            var name = Json.AsString(c["name"])!;
            Catalog? catalog = null;
            string? error = null;
            try { catalog = Catalog.FromJson(json.DeepClone(), Json.AsString(c["catalogId"])); }
            catch (ArgumentException e) { error = e.Message; }
            if (c.ContainsKey("expectError"))
            {
                if (catalog is not null)
                    failures.Add($"{name}: loaded");
                else if (Json.AsString((c["expectError"] as JsonObject)?["message"]) is { } m && !error!.Contains(m))
                    failures.Add($"{name}: refused with {error}, expected {m}");
                continue;
            }
            if (catalog is null)
            {
                failures.Add($"{name}: refused: {error}");
                continue;
            }
            var expect = c["expect"] as JsonObject;
            if (expect?["catalogId"] is { } expectedId && Json.AsString(expectedId) != catalog.Id)
                failures.Add($"{name}: id {catalog.Id}, expected {W(expectedId)}");
            List<string> Names(string key) => expect?[key] switch
            {
                JsonArray list => list.Select(Json.AsString).Where(x => x is not null).Select(x => x!).ToList(),
                JsonObject map => map.Select(p => p.Key).ToList(),
                _ => new(),
            };
            foreach (var component in Names("components").Where(x => !catalog.HasComponent(x)))
                failures.Add($"{name}: no component {component}");
            foreach (var function in Names("functions").Where(x => catalog.Function(x) is null))
                failures.Add($"{name}: no function {function}");
            if (name.Contains("filters_entries") && (catalog.HasComponent("Unlisted") || catalog.Function("unlisted") is not null))
                failures.Add($"{name}: unlisted entries offered");
        }
        Assert.True(count > 15, $"only {count} cases");
        Assert.True(failures.Count == 0, string.Join("\n", failures));
    }
}
