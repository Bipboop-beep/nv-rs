<#
The engine's integration suites (crates/engine/tests, one test binary each) split over CI's parallel Windows
jobs (.github/workflows/ci.yml): together they took more than the 6 hours GitHub gives one job (main's runs were
cancelled from 2026-11-27 on). ci.yml's plan job works the split out once (-Plan) and hands each job its list.
Nothing is left out: the suites come from cargo's own list of the engine's test targets, each one goes to
exactly one shard, one the table below doesn't name too.
A shard runs its suites as the single job did: the same `test` profile (debug assertions and overflow checks on)
and `--workspace`, so the dependencies' features are the whole workspace's (xNVSE's and JIP's `test-support`,
which other crates' tests turn on, among them).

  ./scripts/ci-engine-tests.ps1 -Plan -Shards 4                # the split (and, on CI, the plan job's outputs)
  ./scripts/ci-engine-tests.ps1 -Suites 'typed_fade par_tasks'  # runs those suites as a shard does

How the suites are split: the longest first, each to the shard with the least time so far (the times below,
seconds on a windows-latest runner; a suite not listed counts as $Unlisted seconds; $Build more for each to
compile and link it), ties in ordinal order of the names. A fixed rule on fixed numbers: the same commit always
gives the same shards. When a shard nears the jobs' limit, update the times from a run's logs
(`Running tests\<suite>.rs` to the next one) or add a shard in ci.yml's plan job (the one place that number is
written).
#>
param(
    [switch]$Plan,
    [int]$Shards = 0,
    [string]$Suites
)
$ErrorActionPreference = 'Stop'

if ($PSBoundParameters.ContainsKey('Suites')) {
    # A shard's run: the suites the plan gave it, with `--workspace` (see above).
    $mine = @($Suites.Split(' ', [StringSplitOptions]::RemoveEmptyEntries))
    if ($mine.Count -eq 0) {
        # `cargo test` with no --test would run every target: an empty shard runs nothing.
        Write-Output "no suites in this shard"
        exit 0
    }
    $cargoArgs = @('test', '--locked', '--no-fail-fast', '--workspace') + @($mine | ForEach-Object { '--test'; $_ })
    Write-Output "cargo $($cargoArgs -join ' ')"
    & cargo @cargoArgs
    exit $LASTEXITCODE
}
if (-not $Plan -or $Shards -lt 1) {
    throw "-Plan -Shards <engine tests jobs, 1 or more>, or -Suites '<names>'"
}

# Seconds the suites that take 15 or more ran on CI: means of runs 51156985618 and 51175169526, 2026-12-22,
# windows-latest. The other 287 took 3 on average. Building the 363 took the shards about 12 each.
$Seconds = @{
    typed_explored = 2181; typed_crt = 333; typed_pathing = 310; typed_cell_refs = 286; typed_forms = 249
    typed_shader = 237; typed_magic = 227; typed_animation = 176; typed_interface = 167; typed_branches = 160
    typed_havok_character_controller = 159; typed_gamebryo_animation = 157; typed_havok = 139
    typed_ai_low_process = 94; typed_ai_process = 87; typed_dispatch = 86; typed_ai_process_lists = 82
    typed_game_update = 75; typed_trees = 75; typed_geometry = 74; typed_scripts_commands = 65; typed_culling = 64
    typed_lights = 63; typed_anim_accum = 62; typed_forms_region = 57; typed_ai = 51; typed_anim_keys = 49
    typed_forms_entry_point_function = 45; typed_scripts = 45; typed_task_queue = 42; typed_forms_idle_manager = 41
    typed_particles = 41; typed_ai_actor = 38; typed_ai_playercharacter_p4 = 38; typed_ai_playercharacter_p3 = 37
    typed_ai_steps = 37; typed_havok_bhk = 36; typed_game_sound = 35; typed_fields = 34; typed_lifecycle = 34
    typed_main = 32; typed_nimain = 31; typed_sky = 31; typed_audio_bsaudiomanager = 30; typed_ai_move = 28
    typed_env = 28; typed_forms_combat_formulas = 27; typed_ai_projectile = 24; menu_tiles = 23
    typed_ai_actor_frame = 23; typed_ai_movement = 22; typed_archives_find = 21; typed_ai_update = 20
    typed_crt_nisystem = 20; typed_render = 20; typed_anim_values = 19; typed_archives_finder = 19
    typed_speedtree_00b1ff50 = 19; typed_ai_projectiles = 18; typed_collision = 18; typed_crt_locale = 18
    typed_draw = 18; jip_call_arity = 17; typed_forms_shared_a = 17; typed_interface_caravan = 17; typed_save = 17
    typed_scripts_quest = 17; typed_ai_middle_low_process = 16; typed_ai_projectile_class = 16; typed_crt_lowio = 16
    typed_fade = 16; typed_havok_convex_shapes = 16; typed_ai_combat_utilities = 15; typed_facegen_storage = 15
    typed_facegen_vectors = 15; typed_hud = 15
}
$Unlisted = 3
$Build = 12

# Cargo's own list of the workspace's test targets (tests/*.rs and any a Cargo.toml declares), by package.
$meta = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$owners = @{}
foreach ($package in $meta.packages) {
    foreach ($target in $package.targets) {
        if ($target.kind -contains 'test') {
            $owners[$target.name] = @(@($owners[$target.name]) + @($package.name) | Where-Object { $_ })
        }
    }
}
[string[]]$suites = @($owners.Keys | Where-Object { $owners[$_] -contains 'engine' })
if ($suites.Count -eq 0) { throw "the engine has no test targets" }
[Array]::Sort($suites, [StringComparer]::Ordinal)
# `--workspace --test <suite>` runs every package's target of that name: each suite must be the engine's alone.
$shared = @($suites | Where-Object { $owners[$_].Count -ne 1 })
if ($shared.Count -ne 0) {
    throw "test targets of the engine's that another package has too: $($shared -join ' ')"
}
foreach ($name in $Seconds.Keys) {
    if ($suites -cnotcontains $name) {
        Write-Output "::warning::ci-engine-tests.ps1 times a suite the engine no longer has: $name"
    }
}

# Longest first, ties in the names' ordinal order; each to the shard with the least time so far (ties: the lower
# shard).
$rank = @{}
for ($i = 0; $i -lt $suites.Count; $i++) { $rank[$suites[$i]] = $i }
$cost = { param($s) $Build + $(if ($Seconds.ContainsKey($s)) { $Seconds[$s] } else { $Unlisted }) }
$order = $suites | Sort-Object @{ Expression = { & $cost $_ }; Descending = $true }, @{ Expression = { $rank[$_] } }
$load = @(0) * ($Shards + 1)
$of = @{}
foreach ($s in $order) {
    $best = 1
    for ($k = 2; $k -le $Shards; $k++) {
        if ($load[$k] -lt $load[$best]) { $best = $k }
    }
    $of[$s] = $best
    $load[$best] += & $cost $s
}

# Every suite in exactly one shard: the union of the shards is cargo's list, nothing twice.
$split = [ordered]@{}
$given = @()
for ($k = 1; $k -le $Shards; $k++) {
    $mine = @($suites | Where-Object { $of[$_] -eq $k })
    Write-Output ("shard {0} of {1}: {2} suites, about {3:n0} s: {4}" -f $k, $Shards, $mine.Count, $load[$k], ($mine -join ' '))
    $split["$k"] = $mine -join ' '
    $given += $mine
}
$missing = @($suites | Where-Object { $given -cnotcontains $_ })
$twice = @($given | Group-Object | Where-Object { $_.Count -gt 1 } | ForEach-Object { $_.Name })
if ($given.Count -ne $suites.Count -or $missing.Count -ne 0 -or $twice.Count -ne 0) {
    throw "the shards hold $($given.Count) suites of $($suites.Count); missing: $($missing -join ' '); twice: $($twice -join ' ')"
}
Write-Output "all $($suites.Count) suites of the engine, each in one shard"

# On CI, the plan job's outputs: the number of engine tests jobs, their matrix and each shard's suites.
if ($env:GITHUB_OUTPUT) {
    $matrix = '[' + ((1..$Shards) -join ',') + ']'
    $json = $split | ConvertTo-Json -Compress
    $lines = "count=$Shards`nmatrix=$matrix`nsplit=$json`n"
    [System.IO.File]::AppendAllText($env:GITHUB_OUTPUT, $lines, [System.Text.UTF8Encoding]::new($false))
}
