# Prompt: Sync cascette-rs mirror tool scripts to the wago build database

## Task

Synchronize the build lists in `tools/generate_wow_paths.sh` and
`tools/verify_mirror_sizes.sh` (cascette-rs repository) with the current
state of the cascette-py build database, then verify the result.

## Context

- Repository: `~/Repos/github.com/wowemulation-dev/cascette-rs`
- Database owner repo: `~/Repos/github.com/wowemulation-dev/cascette-py`
- The database is `~/.local/share/cascette-tools/wago_builds.db`, SQLite,
  table `builds`. Note: `cascette.db` in the cascette-py repo root is
  unrelated and empty.
- Products in scope (all WoW, CDN path `tpr/wow`): `wow`,
  `wow_anniversary`, `wow_classic`, `wow_classic_era`,
  `wow_classic_titan`, `wowf`.
- The database is refreshed by a scheduled wago.tools import roughly
  weekly. Imports add new builds and rotate the `cdn_config` of the
  latest build of each product. Expect both changes on every run.

## Procedure

### 1. Check for new imports

Query the import log to confirm whether the database changed since the
last sync (also visible in the `# Generated:` header of
`generate_wow_paths.sh`):

```bash
python3 - <<'EOF'
import sqlite3
con = sqlite3.connect('/home/danielsreichenbach/.local/share/cascette-tools/wago_builds.db')
cur = con.cursor()
for r in cur.execute("SELECT import_time, source, builds_fetched, builds_imported, builds_updated FROM wago_import_log ORDER BY id DESC LIMIT 3"):
    print(r)
EOF
```

If `builds_imported` is 0 and no `cdn_config` values changed, the scripts
may already be in sync — verify anyway (step 3) before doing anything.

### 2. Export builds per product

Run from the cascette-py repo:

```bash
cd ~/Repos/github.com/wowemulation-dev/cascette-py
for p in wow wow_anniversary wow_classic wow_classic_era wow_classic_titan wowf; do
    uv run cascette builds export -f json "/tmp/builds_${p}.json" -p "$p"
done
```

Each JSON entry has `version`, `build_config`, `cdn_config`, and
optionally `product_config`. Assert no entry has a null `build_config`
or `cdn_config` before proceeding.

### 3. Compare exports against the scripts

Parse both scripts and diff against the exports. Key facts:

- `generate_wow_paths.sh` list lines:
  `run_build "$OUTDIR/<product>_<version>_<build_config[:8]>.txt" "$BFT" <product> <build_config> <cdn_config> "$CDN_URL" "$CDN_PATH" [--product-config <product_config>] --paths`
  Each command line is preceded by a comment
  `# <product> <version> bc=<bc[:8]>... cc=<cc[:8]>... [pc=<pc[:8]>...]`.
- `verify_mirror_sizes.sh` list lines:
  `verify_build "<product>" "<version>" "<build_config>" "<cdn_config>"`,
  each preceded by the same comment format.
- Both lists are grouped by product (order: wow, wow_anniversary,
  wow_classic, wow_classic_era, wow_classic_titan, wowf) and sorted
  ascending by version within each product.

Check for: missing builds, extra builds, `build_config`/`cdn_config`/
`product_config` mismatches, duplicates, ordering violations. Report
results per product (db count vs script count in both scripts).

### 4. Regenerate the list sections (only if differences found)

Generate the new list text from the exports in the established format:

- Sort each product's builds ascending by version (split on `.`, compare
  as integers).
- Comment format: `# <product> <version> bc=<bc[:8]>... cc=<cc[:8]>... pc=<pc[:8]>...`
  (the `pc` part only when the DB records a product config).
- `run_build` output filename uses the first 8 hex chars of
  `build_config`.
- Include `--product-config <hash>` between `"$CDN_PATH"` and `--paths`
  only when the DB has a `product_config` for that build.

Then replace the list section in each script (comment line before the
first list line through the last list line), keeping everything above
and below untouched. Watch for stray orphan comment lines left over from
previous partial edits — include them in the replaced range.

Update the `# Generated: YYYY-MM-DD` header in `generate_wow_paths.sh`
to the current date.

### 5. Verify

1. Re-run the comparison from step 3; require zero differences.
2. `bash -n` on both scripts.
3. Check duplicates and version ordering within each product are zero.
4. Run linters on both scripts:
   - `shfmt -d tools/generate_wow_paths.sh tools/verify_mirror_sizes.sh`
     (default style: tabs; must produce no diff)
   - `shellcheck tools/generate_wow_paths.sh` and
     `shellcheck tools/verify_mirror_sizes.sh` (default `style` severity;
     must exit 0).

### 6. Record

- Save a wiki observation summarizing: date, DB import timestamp, number
  of new builds with versions, CDN config rotations with old and new
  hash prefixes, and new total build count.
- Report the changes to the user as tables (new builds, rotated configs)
  plus the verification results.

## Constraints

- Do not hand-edit individual build lines; always regenerate whole list
  sections from the database exports.
- The database is the single source of truth. If a 404 or disagreement
  appears, the database wins.
- No emojis; direct factual language in any prose written.
- Do not commit unless asked.