# Story e29s01: Profile and fix the importer's hot paths

**type:** perf · **risk:** P1 (5 BCP, importer internals) · **context:** e15 spike "After e28"

**Context:** After e28 Annex 2 takes 101 s / 1.32 GB and Annex 3 electricity 110 s / 1.67 GB; the
Supplementary workbook (1,717,444 formula cells, 53 MB) does not finish in 900 s and peaks at
7.23 GB.

## Requirements

#### MODIFIED: Import performance
- Measure first (release build with debug symbols, `/usr/bin/time -l`, a sampling profiler) on
  small, medium and truncated workbooks; fix the hot paths found, not guessed ones.
- Import results unchanged: the measure output (shares, reasons, value comparison) of both
  samples is identical before and after.

## Verification
- `cargo test -p eightball-excel`; measure output diff on the first sample and on the Ofgem
  workbooks that finish; before/after time and peak RSS recorded in the spike.
