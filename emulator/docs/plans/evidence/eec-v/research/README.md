# EEC-V research runs: tools and outputs

These are the tools and raw outputs of the V3-R, V4-R and V5-R research steps of [`build-plan.md`](../build-plan.md) §3, from 2026-11-25. The notes and claim tables are kept where each step's acceptance puts them:

| Step | Notes and claims | Here |
|---|---|---|
| V3-R | [`key-census.md`](../key-census.md); the listing is in [`web/dl-dantob/`](../web/dl-dantob/) | `v3r/V3R.tsv`, `v3r/inline-roles.tsv`, `v3r/tools/`, `v3r/out/` |
| V4-R | `research/05-hardware-io/boards/eec-v/rom-evidence-v4r.md` (all families); `research/02-processors/8065/v2-groundwork/ATAFF-v4r.md` and `PYAF2-v4r.md` | `v4r/tools/`, `v4r/out/` |
| V5-R | `research/02-processors/8065/v2-groundwork/ATAFF-v5r.md` and `PYAF2-v5r.md` | `v5r/tools/` |

The V2-R tools are in `research/02-processors/8065/v2-groundwork/tools/`. Every plan change these runs propose is a row of [`plan-deltas.md`](../plan-deltas.md).

The tools are stdlib Python, run with `python3 -I`. They read:
- the `eec-dis` binary from `EEC_DIS` (default: `eec-dis` on `PATH`);
- the images from `EEC_CALIBRATIONS` (default `research/09-calibrations`);
- the checkout root from `EEC_ROOT` (default `.`).

The pinned `eec-dis` copy, the linear listings (`lin/`, `lst/`) and the walk pickles (`v3r/out/walks/`) are not kept; the tools regenerate them.
