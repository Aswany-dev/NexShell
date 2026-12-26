# Custom Challenge Format (`v1.0`)

NexShell allows learners, instructors, and community contributors to author, export, import, and run custom Linux scenarios inside the isolated virtual terminal.

You can create challenges visually in **Academy → Challenges → Create Custom Challenge**, or import/export portable JSON documents conforming to `format_version: "1.0"`.

## Storage & Update Safety

Custom challenges are persisted locally at:

```text
<data_dir>/custom_challenges.json
```

The incremental updater explicitly protects `custom_challenges.json` from being overwritten or deleted during updates.

## Export Wrapper Schema

```json
{
  "format_version": "1.0",
  "challenge": {
    "id": "custom-fix-deploy-flag",
    "number": 1,
    "title": "Fix Deployment Script Permission",
    "track_id": "custom",
    "difficulty": "Beginner",
    "estimated_min": 5,
    "xp": 75,
    "scenario": "A staging deploy script cannot run because execute permissions were stripped.",
    "prompt": "Inspect /tmp/deploy.sh and make it executable by its owner.",
    "expected_output": "-rwxr-xr-x /tmp/deploy.sh",
    "commands_covered": ["ls", "chmod"],
    "hints": [
      "Inspect permissions using ls -l /tmp/deploy.sh.",
      "Run chmod 755 /tmp/deploy.sh."
    ],
    "solution_explanation": "Adding execute permission lets the shell invoke the script directly.",
    "solution_commands": [
      "ls -l /tmp/deploy.sh",
      "chmod 755 /tmp/deploy.sh"
    ],
    "setup_vfs": [
      {
        "kind": "write_file",
        "path": "/tmp/deploy.sh",
        "content": "#!/bin/bash\necho \"deployed\"\n",
        "mode": "644"
      }
    ],
    "checks": [
      {
        "kind": "file_executable",
        "path": "/tmp/deploy.sh"
      }
    ]
  }
}
```

## Validation Rules

- `format_version`: must use major version `1` (e.g. `"1.0"`). Raw `ChallengeScenario` objects are also accepted on import.
- `id`: lowercase ASCII letters, digits, `-`, or `_` (max 64 characters). Saved IDs are automatically prefixed with `custom-`.
- `title`, `scenario`, `prompt`: required non-empty strings.
- `difficulty`: one of `"Beginner"`, `"Intermediate"`, `"Advanced"`, `"Professional"`.
- `xp`: integer between `10` and `500`.
- `checks`: must contain at least **one** validation rule.
- Paths in `setup_vfs` and `checks` must be non-empty and must not contain null bytes. All paths stay strictly inside the virtual filesystem (supports `~/` expansion across all 5 simulated distros).

## Supported `setup_vfs` Actions

| `kind` | Fields | Description |
| ------ | ------ | ----------- |
| `mkdir` | `path`, `mode?` | Creates a directory (and parents). |
| `write_file` | `path`, `content`, `mode?`, `owner?`, `group?` | Creates or overwrites a file with optional POSIX metadata. |
| `stop_service` | `service` | Marks a simulated systemd unit as inactive. |
| `start_service` | `service` | Marks a simulated systemd unit as active. |
| `spawn_process` | `user`, `command` | Adds a simulated process to `ps`. |
| `add_journal_log` | `unit`, `priority`, `message` | Appends a simulated log entry for `journalctl`. |

## Supported `checks` Rules

| `kind` | Fields | Description |
| ------ | ------ | ----------- |
| `file_exists` | `value` | File exists inside the VFS. |
| `file_not_exists` | `value` | File does not exist inside the VFS. |
| `dir_exists` | `value` | Directory exists inside the VFS. |
| `file_contains` | `path`, `value` | File contains the substring. |
| `file_contains_any` | `path`, `values[]` | File contains at least one listed substring. |
| `file_mode` | `path`, `value` | File octal permissions match exactly (e.g. `"755"`). |
| `file_mode_one_of` | `path`, `values[]` | File octal permissions match any listed value. |
| `file_executable` | `path` | File has execute permission set. |
| `file_owner` | `path`, `value` | File owner matches username. |
| `file_group` | `path`, `value` | File group matches group name. |
| `service_active` | `value` | Simulated service unit is running. |
| `process_absent` | `value` | No simulated process matches pattern. |
| `package_installed` | `value` | Simulated package is installed. |
| `command_used` | `value` | Learner ran the specified command name. |
| `exit_code` | `value` | Last command exited with this numeric code. |
| `stdout_contains` | `value` | Last stdout contains substring. |
| `stdout_regex` | `value` | Last stdout matches regex. |
| `cwd_equals` | `value` | Tab working directory equals path. |
