# A2UI v1.0 specification files

Copied from <https://github.com/a2ui-project/a2ui> at commit
`1dbe86a942579cc83a1d657213f0db3b881632ae` (Apache License 2.0, see `LICENSE`).

| File | Source |
|---|---|
| `agent_to_renderer.json`, `renderer_to_agent.json`, `common_types.json`, `renderer_capabilities.json` | `specification/v1_0/json/` |
| `basic_catalog.json` | `catalogs/basic/v1/catalog.json` |
| `examples/*.json` | `catalogs/basic/v1/examples/` — `{name, description, messages[]}`; used as test inputs and player samples |
| `docs/a2ui_protocol.md`, `docs/a2ui_custom_functions.md` | `specification/v1_0/docs/` — the normative protocol text |
| `conformance/*.json`, `conformance/node_resolution.md` | `conformance/core/*.yaml` (v1.0 suites; the v0.8/v0.9, adapter and timing suites are left out), converted to JSON unchanged |
