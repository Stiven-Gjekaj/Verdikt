# The JSON report

`verdikt check --format json` writes the full report. The field `schema`
gives the version of the form. It goes up when a field changes its meaning
or goes away. A new field does not change it.

```json
{
  "schema": 1,
  "generator": "verdikt 1.0.0",
  "mods": [
    { "name": "Better Water", "source": "mods/Better Water.zip", "format": "zip", "files": 3, "bytes": 5120 }
  ],
  "conflicts": [
    {
      "path": "skse/plugins/betterwater.ini",
      "severity": "high",
      "providers": [
        { "mod": "Better Water", "hash": "4f2a...", "size": 32 },
        { "mod": "Water Patch", "hash": "9c1d...", "size": 48 }
      ],
      "winner": "Water Patch",
      "diff": {
        "kind": "keys",
        "changes": [
          {
            "key": "[Water] fReflection",
            "values": [
              { "mod": "Better Water", "value": "0.8" },
              { "mod": "Water Patch", "value": "0.6" }
            ]
          }
        ]
      }
    }
  ],
  "redundant": [
    { "path": "textures/water/water01.dds", "mods": ["Water Patch", "HD Rocks"] }
  ],
  "pairs": [
    {
      "mod_a": "Better Water",
      "mod_b": "Water Patch",
      "count": 1,
      "max_severity": "high",
      "severity_counts": { "high": 1 },
      "files": [{ "path": "skse/plugins/betterwater.ini", "severity": "high", "winner": "Water Patch" }]
    }
  ]
}
```

## Fields

| Field | Meaning |
|---|---|
| `mods` | The mods in load order. `plugins` lists the Bethesda plugins with their masters. |
| `conflicts` | The paths that two or more mods have with different content. `providers` is in load order. `container` names the BSA or BA2 archive that holds a copy. |
| `conflicts[].diff` | Only with `--deep`. `kind` is `keys`, `lines`, or `skipped`. |
| `redundant` | The paths that two or more mods have with the same content. |
| `pairs` | For each pair of mods, the paths where the two differ. `mod_a` loads before `mod_b`. |
| `suggested_order` | Only with `--suggest-order`. |
| `registry` | The entries of the registry that match the mods. |
| `patches` | Only with `--patch`. The merged INI files and the keys that two mods set to different values. |
| `warnings` | Problems that did not stop the check. |

A field with no value is left out.
