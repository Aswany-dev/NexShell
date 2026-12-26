# NexShell Plugin API (`v1.0`)

NexShell supports safe, declarative extensions for adding simulated terminal commands and offline educational modules without ever compromising host OS isolation.

Manage plugins in **Settings → Plugins & Extensions**. Installed plugin state is stored at `<data_dir>/plugins/plugins.json` and is protected from incremental updater overwrites.

## Security & Sandbox Guarantees

1. **Zero Host Execution**: Plugins are declarative JSON manifests (`PluginManifest`). They cannot run host binaries, load native DLLs/shared objects, or open outbound network sockets.
2. **Versioned Compatibility Check**: Manifests declare `api_version` (`"1.0"`) and optional `min_app_version`. Incompatible major versions or newer minimum app versions are rejected.
3. **No Built-In Shadowing**: Plugin commands cannot collide with built-in commands in `nexshell-shell::registry`, shell keywords (`if`, `for`, `local`, etc.), or commands from another already-enabled plugin.
4. **Explicit Permissions**: Commands must declare the permissions required by their action:
   - `read_vfs`: Read files or list directories inside the simulated VFS.
   - `write_vfs`: Write/append files **strictly under `/tmp/` or `~/`** (double-checked at both manifest validation time and execution time).
   - `read_env`: Expand `{{env:NAME}}` placeholders inside output/file templates.
   - `read_runtime`: Inspect simulated `services`, `processes`, or `packages`.
5. **Documentation Integration**: Enabled plugin commands automatically appear in `help`, `man`, `type`, Learn While Typing hover docs, and the **Offline Documentation Center** (`Plugin` category). Enabled educational modules appear in **Docs → Offline Guides & Modules**.

## Manifest Schema

```json
{
  "api_version": "1.0",
  "id": "hello-lab",
  "name": "Hello Lab Helper",
  "version": "1.0.0",
  "min_app_version": "1.0.0",
  "author": "Community Author",
  "description": "Adds a safe sandboxed greeting command and quick cheat-sheet module.",
  "permissions": ["read_env"],
  "commands": [
    {
      "name": "greet",
      "summary": "Print a sandboxed welcome banner.",
      "syntax": "greet [NAME]",
      "args": [{ "name": "NAME", "description": "Optional name to greet" }],
      "flags": [],
      "examples": ["greet", "greet Linux"],
      "action": {
        "kind": "print_template",
        "template": "Hello {{arg1}} from {{user}}@{{hostname}} ({{distro}}) in {{cwd}}!"
      }
    }
  ],
  "modules": [
    {
      "title": "Custom Plugin Quick Guide",
      "summary": "How declarative NexShell plugins extend the terminal safely.",
      "content": "Plugins run entirely inside the simulator with explicit permissions.",
      "tips": ["Try running greet inside the shell after installing."],
      "example_commands": ["greet", "help"]
    }
  ]
}
```

## Supported Command Actions (`action.kind`)

| `kind` | Required Permission | Fields |
| ------ | ------------------- | ------ |
| `print_template` | `read_env` if using `{{env:...}}` | `template` |
| `read_vfs_file` | `read_vfs` | `path`, `arg_index?` |
| `list_vfs_dir` | `read_vfs` | `path`, `arg_index?` |
| `write_vfs_file` | `write_vfs` (+ `read_env` if using `{{env:...}}`) | `path` (`/tmp/...` or `~/...`), `template`, `append?` |
| `inspect_runtime` | `read_runtime` | `target` (`"services"`, `"processes"`, `"packages"`) |

### Template Placeholders

`{{args}}`, `{{arg1}}`, `{{arg2}}`, `{{argc}}`, `{{cwd}}`, `{{user}}`, `{{distro}}`, `{{hostname}}`, `{{stdin}}`, and `{{env:KEY}}` (requires `read_env`).

## Bundled Sample Plugins

| ID | Command | Permissions | Default |
| -- | ------- | ----------- | ------- |
| `sys-checklist` | `syscheck` | `read_runtime` | Enabled |
| `perm-calc` | `permcalc` | None | Enabled |
| `log-note` | `lognote` | `write_vfs`, `read_env` | Disabled |
